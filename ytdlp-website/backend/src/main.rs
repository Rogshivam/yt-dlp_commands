mod models;
mod runner;

use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json,
    },
    routing::{delete, get, post},
    Router,
};
use dashmap::DashMap;
use futures_util::stream::Stream;
use models::{
    map_ytdlp_raw, DownloadRequest, DownloadStartResponse, HealthResponse, InspectRequest,
    InspectResponse, JobEvent, JobSummary,
};
use moka::future::Cache;
use runner::{build_ytdlp_args, probe_binary, run_download_job, validate_http_url};
use std::{
    convert::Infallible,
    net::SocketAddr,
    path::PathBuf,
    process::Stdio,
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::{
    process::Command,
    sync::{broadcast, Semaphore},
    task::JoinHandle,
};
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use tokio_util::io::ReaderStream;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

struct JobRecord {
    id: String,
    url: String,
    status: String,
    filename: Option<String>,
    file_path: Option<PathBuf>,
    size_bytes: Option<u64>,
    error: Option<String>,
    tx: broadcast::Sender<JobEvent>,
    handle: Option<JoinHandle<()>>,
    dir: PathBuf,
    created_at: SystemTime,
}

struct AppState {
    jobs: DashMap<String, JobRecord>,
    inspect_cache: Cache<String, InspectResponse>,
    semaphore: Arc<Semaphore>,
    downloads_root: PathBuf,
}

fn load_dotenv() {
    let Ok(content) = std::fs::read_to_string(".env") else {
        return;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            let key = key.trim();
            let val = val.trim().trim_matches('"').trim_matches('\'');
            if !key.is_empty() && std::env::var_os(key).is_none() {
                std::env::set_var(key, val);
            }
        }
    }
}

#[tokio::main]
async fn main() {
    load_dotenv();

    let downloads_root = std::env::var("DOWNLOADS_ROOT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("ytdlp_web_jobs"));
    let _ = tokio::fs::create_dir_all(&downloads_root).await;

    let max_concurrent_jobs: usize = std::env::var("MAX_CONCURRENT_JOBS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(4);

    let job_ttl_secs: u64 = std::env::var("JOB_TTL_SECS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|&n| n > 0)
        .unwrap_or(1800);

    let state = Arc::new(AppState {
        jobs: DashMap::new(),
        inspect_cache: Cache::builder()
            .max_capacity(200)
            .time_to_live(Duration::from_secs(600))
            .build(),
        semaphore: Arc::new(Semaphore::new(max_concurrent_jobs)),
        downloads_root,
    });

    // Background TTL cleanup for completed/errored jobs older than JOB_TTL_SECS
    let cleanup_state = Arc::clone(&state);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(120));
        loop {
            interval.tick().await;
            let now = SystemTime::now();
            let mut expired = Vec::new();
            for entry in cleanup_state.jobs.iter() {
                if entry.status == "completed" || entry.status == "error" || entry.status == "cancelled" {
                    if let Ok(age) = now.duration_since(entry.created_at) {
                        if age > Duration::from_secs(job_ttl_secs) {
                            expired.push((entry.key().clone(), entry.dir.clone()));
                        }
                    }
                }
            }
            for (id, dir) in expired {
                cleanup_state.jobs.remove(&id);
                let _ = tokio::fs::remove_dir_all(dir).await;
            }
        }
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/api/health", get(health_handler))
        .route("/metrics", get(metrics_handler))
        .route("/api/inspect", post(inspect_handler))
        .route("/api/download", post(download_handler))
        .route("/api/jobs/:id", get(job_status_handler))
        .route("/api/jobs/:id", delete(cancel_job_handler))
        .route("/api/jobs/:id/events", get(job_events_handler))
        .route("/api/jobs/:id/file", get(job_file_handler))
        .layer(cors)
        .with_state(state);

    let host = std::env::var("HOST")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(8080);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .expect("Invalid HOST or PORT");
    println!("yt-dlp Rust backend listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_handler(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let (yt_dlp, ffmpeg) = tokio::join!(
        probe_binary("yt-dlp", "--version"),
        probe_binary("ffmpeg", "-version")
    );
    let active_jobs = state
        .jobs
        .iter()
        .filter(|j| j.status == "queued" || j.status == "running" || j.status == "postprocessing")
        .count();

    Json(HealthResponse {
        ok: yt_dlp.is_some(),
        yt_dlp,
        ffmpeg,
        active_jobs,
    })
}

async fn inspect_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<InspectRequest>,
) -> Result<Json<InspectResponse>, (StatusCode, String)> {
    let valid_url = validate_http_url(&payload.url).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let cache_key = format!("{}|flat={}", valid_url, payload.flat_playlist);

    if let Some(mut cached) = state.inspect_cache.get(&cache_key).await {
        cached.cached = true;
        return Ok(Json(cached));
    }

    let mut args = vec![
        "--dump-single-json".to_string(),
        "--no-warnings".to_string(),
    ];
    if payload.flat_playlist {
        args.push("--flat-playlist".to_string());
    } else {
        args.push("--no-playlist".to_string());
    }
    args.push(valid_url.clone());

    let out = Command::new("yt-dlp")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to execute yt-dlp: {e}"),
            )
        })?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err((
            StatusCode::BAD_GATEWAY,
            format!("yt-dlp inspect failed: {}", err.trim()),
        ));
    }

    let raw: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Invalid JSON from yt-dlp: {e}"),
        )
    })?;

    let resp = map_ytdlp_raw(&raw, false);
    state.inspect_cache.insert(cache_key, resp.clone()).await;
    Ok(Json(resp))
}

async fn download_handler(
    State(state): State<Arc<AppState>>,
    Json(mut payload): Json<DownloadRequest>,
) -> Result<Json<DownloadStartResponse>, (StatusCode, String)> {
    let valid_url = validate_http_url(&payload.url).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    payload.url = valid_url;

    let job_id = Uuid::new_v4().to_string();
    let job_dir = state.downloads_root.join(&job_id);
    let preview_args = build_ytdlp_args(&payload, &job_dir);
    let command_preview = format!("yt-dlp {}", preview_args.join(" "));

    let (tx, _rx) = broadcast::channel::<JobEvent>(256);
    let tx_clone = tx.clone();
    let state_clone = Arc::clone(&state);
    let id_clone = job_id.clone();
    let dir_clone = job_dir.clone();

    let handle = tokio::spawn(async move {
        let _permit = match state_clone.semaphore.acquire().await {
            Ok(p) => p,
            Err(_) => return,
        };

        if let Some(mut job) = state_clone.jobs.get_mut(&id_clone) {
            job.status = "running".into();
        }

        match run_download_job(payload, dir_clone, tx_clone.clone()).await {
            Ok((path, filename, size_bytes)) => {
                if let Some(mut job) = state_clone.jobs.get_mut(&id_clone) {
                    job.status = "completed".into();
                    job.file_path = Some(path);
                    job.filename = Some(filename.clone());
                    job.size_bytes = Some(size_bytes);
                }
                let _ = tx_clone.send(JobEvent::Completed {
                    filename,
                    size_bytes,
                });
            }
            Err(err_msg) => {
                if let Some(mut job) = state_clone.jobs.get_mut(&id_clone) {
                    job.status = "error".into();
                    job.error = Some(err_msg.clone());
                }
                let _ = tx_clone.send(JobEvent::Error { message: err_msg });
            }
        }
    });

    state.jobs.insert(
        job_id.clone(),
        JobRecord {
            id: job_id.clone(),
            url: String::new(),
            status: "queued".into(),
            filename: None,
            file_path: None,
            size_bytes: None,
            error: None,
            tx,
            handle: Some(handle),
            dir: job_dir,
            created_at: SystemTime::now(),
        },
    );

    Ok(Json(DownloadStartResponse {
        job_id,
        command_preview,
    }))
}

async fn job_status_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<JobSummary>, StatusCode> {
    let job = state.jobs.get(&id).ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(JobSummary {
        id: job.id.clone(),
        url: job.url.clone(),
        status: job.status.clone(),
        filename: job.filename.clone(),
        size_bytes: job.size_bytes,
        error: job.error.clone(),
    }))
}

async fn cancel_job_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let (_, mut job) = state.jobs.remove(&id).ok_or(StatusCode::NOT_FOUND)?;
    if let Some(handle) = job.handle.take() {
        handle.abort();
    }
    let _ = tokio::fs::remove_dir_all(&job.dir).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn job_events_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, StatusCode> {
    let job = state.jobs.get(&id).ok_or(StatusCode::NOT_FOUND)?;
    let rx = job.tx.subscribe();
    let initial_status = job.status.clone();
    let initial_filename = job.filename.clone();
    let initial_size = job.size_bytes;
    let initial_error = job.error.clone();
    drop(job);

    let live_stream = BroadcastStream::new(rx).filter_map(|res| match res {
        Ok(ev) => {
            let json = serde_json::to_string(&ev).unwrap_or_default();
            Some(Ok(Event::default().data(json)))
        }
        Err(_) => None,
    });

    // If the job already finished before SSE connected, emit its terminal event right away
    let pre_event = match initial_status.as_str() {
        "completed" => Some(JobEvent::Completed {
            filename: initial_filename.unwrap_or_else(|| "download".into()),
            size_bytes: initial_size.unwrap_or(0),
        }),
        "error" => Some(JobEvent::Error {
            message: initial_error.unwrap_or_else(|| "Unknown error".into()),
        }),
        _ => None,
    };

    let prefix = futures_util::stream::iter(pre_event.into_iter().map(|ev| {
        let json = serde_json::to_string(&ev).unwrap_or_default();
        Ok::<Event, Infallible>(Event::default().data(json))
    }));

    let combined = prefix.chain(live_stream);

    Ok(Sse::new(combined).keep_alive(KeepAlive::default()))
}

async fn job_file_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let (file_path, filename) = {
        let job = state
            .jobs
            .get(&id)
            .ok_or((StatusCode::NOT_FOUND, "Job not found".to_string()))?;
        let path = job
            .file_path
            .clone()
            .ok_or((StatusCode::CONFLICT, "File not ready yet".to_string()))?;
        let name = job
            .filename
            .clone()
            .unwrap_or_else(|| "download".to_string());
        (path, name)
    };

    let file = tokio::fs::File::open(&file_path).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to open output file: {e}"),
        )
    })?;

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let safe_name = filename.replace('"', "_");

    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{safe_name}\""),
            ),
        ],
        body,
    ))
}

async fn metrics_handler(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut queued = 0usize;
    let mut running = 0usize;
    let mut postprocessing = 0usize;
    let mut completed = 0usize;
    let mut error = 0usize;
    let mut cancelled = 0usize;

    for job in state.jobs.iter() {
        match job.status.as_str() {
            "queued" => queued += 1,
            "running" => running += 1,
            "postprocessing" => postprocessing += 1,
            "completed" => completed += 1,
            "error" => error += 1,
            "cancelled" => cancelled += 1,
            _ => {}
        }
    }

    let active = queued + running + postprocessing;
    let cache_entries = state.inspect_cache.entry_count();

    let body = format!(
        "# HELP ytdlp_up Whether the yt-dlp backend is up.\n\
         # TYPE ytdlp_up gauge\n\
         ytdlp_up 1\n\
         # HELP ytdlp_active_jobs Currently active download jobs.\n\
         # TYPE ytdlp_active_jobs gauge\n\
         ytdlp_active_jobs {active}\n\
         # HELP ytdlp_jobs_by_status Jobs currently tracked by status.\n\
         # TYPE ytdlp_jobs_by_status gauge\n\
         ytdlp_jobs_by_status{{status=\"queued\"}} {queued}\n\
         ytdlp_jobs_by_status{{status=\"running\"}} {running}\n\
         ytdlp_jobs_by_status{{status=\"postprocessing\"}} {postprocessing}\n\
         ytdlp_jobs_by_status{{status=\"completed\"}} {completed}\n\
         ytdlp_jobs_by_status{{status=\"error\"}} {error}\n\
         ytdlp_jobs_by_status{{status=\"cancelled\"}} {cancelled}\n\
         # HELP ytdlp_inspect_cache_entries Number of cached inspect responses.\n\
         # TYPE ytdlp_inspect_cache_entries gauge\n\
         ytdlp_inspect_cache_entries {cache_entries}\n"
    );

    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
}
