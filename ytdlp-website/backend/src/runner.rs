use crate::models::{DownloadRequest, JobEvent, MediaMode};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::broadcast;
use url::Url;

pub fn validate_http_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed.to_string()),
        other => Err(format!("Unsupported URL scheme: {other}")),
    }
}

pub async fn probe_binary(bin: &str, version_flag: &str) -> Option<String> {
    let out = Command::new(bin)
        .arg(version_flag)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().next().map(|s| s.trim().to_string())
}

pub fn build_ytdlp_args(req: &DownloadRequest, out_dir: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--newline".into(),
        "--no-warnings".into(),
        "--progress-template".into(),
        "download:__PROG__|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress._downloaded_bytes_str)s|%(progress._total_bytes_str)s".into(),
        "--paths".into(),
        out_dir.to_string_lossy().to_string(),
        "-o".into(),
        "%(title).120s [%(id)s].%(ext)s".into(),
    ];

    if req.common.restrict_filenames {
        args.push("--restrict-filenames".into());
    }

    if req.common.playlist_mode == "playlist" {
        args.push("--yes-playlist".into());
        if let Some(items) = req
            .common
            .playlist_items
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            args.push("--playlist-items".into());
            args.push(items.into());
        }
    } else {
        args.push("--no-playlist".into());
    }

    if let Some(sec) = req
        .common
        .download_sections
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("--download-sections".into());
        args.push(sec.into());
    }

    if let Some(rate) = req
        .common
        .rate_limit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("-r".into());
        args.push(rate.into());
    }

    if let Some(proxy) = req
        .common
        .proxy
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        args.push("--proxy".into());
        args.push(proxy.into());
    }

    if req.common.use_aria2c {
        args.push("--external-downloader".into());
        args.push("aria2c".into());
    }

    match req.mode {
        MediaMode::Video => {
            if let Some(v) = &req.video {
                let fmt = match v.quality.as_str() {
                    "custom" => v
                        .format_id
                        .clone()
                        .unwrap_or_else(|| "bestvideo+bestaudio/best".into()),
                    "2160" | "1080" | "720" | "480" | "360" => {
                        let codec_filter = match v.codec_pref.as_deref() {
                            Some("h264") => "[vcodec^=avc1]",
                            Some("vp9") => "[vcodec^=vp9]",
                            Some("av1") => "[vcodec^=av01]",
                            _ => "",
                        };
                        format!(
                            "bestvideo[height<={}]{}+bestaudio/best[height<={}]/best",
                            v.quality, codec_filter, v.quality
                        )
                    }
                    _ => "bestvideo+bestaudio/best".into(),
                };
                args.push("-f".into());
                args.push(fmt);

                if v.container != "auto" && !v.container.is_empty() {
                    args.push("--merge-output-format".into());
                    args.push(v.container.clone());
                }

                if v.write_subs {
                    args.push("--write-sub".into());
                }
                if v.write_auto_subs {
                    args.push("--write-auto-sub".into());
                }
                if v.embed_subs {
                    args.push("--embed-subs".into());
                }
                if let Some(lang) = v
                    .sub_lang
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push("--sub-lang".into());
                    args.push(lang.into());
                }
                if let Some(sf) = v
                    .sub_format
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push("--sub-format".into());
                    args.push(sf.into());
                }
                if let Some(sb) = v
                    .sponsorblock_remove
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    args.push("--sponsorblock-remove".into());
                    args.push(sb.into());
                }
            }
        }
        MediaMode::Audio => {
            args.push("-x".into());
            if let Some(a) = &req.audio {
                args.push("-f".into());
                args.push("bestaudio/best".into());
                args.push("--audio-format".into());
                args.push(a.format.clone());
                args.push("--audio-quality".into());
                args.push(a.quality.clone());
                if a.embed_thumbnail {
                    args.push("--embed-thumbnail".into());
                }
                if a.add_metadata {
                    args.push("--add-metadata".into());
                }
            }
        }
        MediaMode::Image => {
            if let Some(img) = &req.image {
                if img.mode == "frame" {
                    // Download best video up to 1080p so ffmpeg can extract an exact frame cleanly
                    args.push("-f".into());
                    args.push("bestvideo[height<=1080]/best[height<=1080]/best".into());
                } else {
                    args.push("--skip-download".into());
                    if img.mode == "all_thumbnails" {
                        args.push("--write-all-thumbnails".into());
                    } else {
                        args.push("--write-thumbnail".into());
                    }
                    if img.convert_format != "original" && !img.convert_format.is_empty() {
                        args.push("--convert-thumbnails".into());
                        args.push(img.convert_format.clone());
                    }
                }
            }
        }
    }

    args.push(req.url.clone());
    args
}

pub fn parse_progress_line(line: &str) -> Option<JobEvent> {
    let rest = line.strip_prefix("__PROG__|")?;
    let parts: Vec<&str> = rest.split('|').collect();
    if parts.len() < 5 {
        return None;
    }
    let pct_str = parts[0].trim().trim_end_matches('%');
    let percent = pct_str.parse::<f64>().unwrap_or(0.0);
    Some(JobEvent::Progress {
        percent,
        speed: parts[1].trim().to_string(),
        eta: parts[2].trim().to_string(),
        downloaded: parts[3].trim().to_string(),
        total: parts[4].trim().to_string(),
    })
}

pub async fn run_download_job(
    req: DownloadRequest,
    out_dir: PathBuf,
    tx: broadcast::Sender<JobEvent>,
) -> Result<(PathBuf, String, u64), String> {
    tokio::fs::create_dir_all(&out_dir)
        .await
        .map_err(|e| format!("Failed to create job directory: {e}"))?;

    let args = build_ytdlp_args(&req, &out_dir);
    let _ = tx.send(JobEvent::Status {
        status: "running".into(),
        message: "Spawning yt-dlp...".into(),
    });

    let mut child = Command::new("yt-dlp")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            format!(
                "Failed to spawn yt-dlp (is yt-dlp installed and on PATH?): {e}"
            )
        })?;

    let stdout = child.stdout.take().ok_or("Missing stdout")?;
    let stderr = child.stderr.take().ok_or("Missing stderr")?;

    let tx_err = tx.clone();
    let err_handle = tokio::spawn(async move {
        let mut reader = BufReader::new(stderr).lines();
        let mut collected = Vec::new();
        while let Ok(Some(line)) = reader.next_line().await {
            let _ = tx_err.send(JobEvent::Log { line: line.clone() });
            collected.push(line);
        }
        collected
    });

    let mut out_reader = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = out_reader.next_line().await {
        if let Some(prog) = parse_progress_line(&line) {
            let _ = tx.send(prog);
        } else {
            let _ = tx.send(JobEvent::Log { line });
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("yt-dlp wait failed: {e}"))?;
    let stderr_lines = err_handle.await.unwrap_or_default();

    if !status.success() {
        let err_tail = stderr_lines
            .into_iter()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(if err_tail.is_empty() {
            format!("yt-dlp exited with status {status}")
        } else {
            err_tail
        });
    }

    // Check if we need ffmpeg frame extraction for Image::frame mode
    if matches!(req.mode, MediaMode::Image) {
        if let Some(img) = &req.image {
            if img.mode == "frame" {
                let ts = img
                    .frame_timestamp
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("00:00:05");
                let ext = if img.convert_format == "original" || img.convert_format.is_empty() {
                    "png"
                } else {
                    img.convert_format.as_str()
                };
                let src_file = find_largest_file(&out_dir).await?;
                let frame_name = format!("frame_{}.{ext}", ts.replace(':', "-"));
                let frame_path = out_dir.join(&frame_name);

                let _ = tx.send(JobEvent::Status {
                    status: "postprocessing".into(),
                    message: format!("Extracting frame at {ts} via ffmpeg..."),
                });

                let ff_status = Command::new("ffmpeg")
                    .args([
                        "-y",
                        "-ss",
                        ts,
                        "-i",
                        &src_file.to_string_lossy(),
                        "-frames:v",
                        "1",
                        &frame_path.to_string_lossy(),
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .kill_on_drop(true)
                    .status()
                    .await
                    .map_err(|e| format!("Failed to run ffmpeg: {e}"))?;

                if !ff_status.success() {
                    return Err("ffmpeg frame extraction failed".into());
                }
                let _ = tokio::fs::remove_file(&src_file).await;
            }
        }
    }

    let final_file = find_largest_file(&out_dir).await?;
    let meta = tokio::fs::metadata(&final_file)
        .await
        .map_err(|e| format!("Stat error: {e}"))?;
    let filename = final_file
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());

    Ok((final_file, filename, meta.len()))
}

async fn find_largest_file(dir: &Path) -> Result<PathBuf, String> {
    let mut entries = tokio::fs::read_dir(dir)
        .await
        .map_err(|e| format!("Read dir error: {e}"))?;
    let mut best: Option<(PathBuf, u64)> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        if let Ok(meta) = entry.metadata().await {
            if meta.is_file() {
                let len = meta.len();
                if best.as_ref().map(|(_, b)| len > *b).unwrap_or(true) {
                    best = Some((entry.path(), len));
                }
            }
        }
    }
    best.map(|(p, _)| p)
        .ok_or_else(|| "No output file produced by yt-dlp".into())
}
