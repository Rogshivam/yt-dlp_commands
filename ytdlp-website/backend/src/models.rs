use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub ok: bool,
    pub yt_dlp: Option<String>,
    pub ffmpeg: Option<String>,
    pub active_jobs: usize,
}

#[derive(Debug, Deserialize)]
pub struct InspectRequest {
    pub url: String,
    #[serde(default)]
    pub flat_playlist: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatInfo {
    pub format_id: String,
    pub ext: String,
    pub resolution: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<u64>,
    pub filesize_approx: Option<u64>,
    pub tbr: Option<f64>,
    pub abr: Option<f64>,
    pub vbr: Option<f64>,
    pub format_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThumbnailInfo {
    pub id: Option<String>,
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub resolution: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistEntry {
    pub id: Option<String>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectResponse {
    pub id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub view_count: Option<u64>,
    pub upload_date: Option<String>,
    pub thumbnail: Option<String>,
    pub webpage_url: Option<String>,
    pub is_playlist: bool,
    pub entries: Vec<PlaylistEntry>,
    pub formats: Vec<FormatInfo>,
    pub thumbnails: Vec<ThumbnailInfo>,
    pub subtitles: Vec<String>,
    pub auto_subtitles: Vec<String>,
    pub cached: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaMode {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VideoOptions {
    pub quality: String,            // "best", "2160", "1080", "720", "480", "360", or "custom"
    pub format_id: Option<String>,  // used when quality == "custom"
    pub container: String,          // "mp4", "mkv", "webm", "auto"
    pub codec_pref: Option<String>, // "h264", "vp9", "av1"
    pub write_subs: bool,
    pub write_auto_subs: bool,
    pub embed_subs: bool,
    pub sub_lang: Option<String>,
    pub sub_format: Option<String>,
    pub sponsorblock_remove: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AudioOptions {
    pub format: String,  // "mp3", "m4a", "flac", "opus", "wav", "aac", "best"
    pub quality: String, // "0", "2", "5", "128K", "192K", "320K"
    pub embed_thumbnail: bool,
    pub add_metadata: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ImageOptions {
    pub mode: String,           // "thumbnail", "all_thumbnails", "frame"
    pub convert_format: String, // "jpg", "png", "webp", "original"
    pub frame_timestamp: Option<String>, // e.g. "00:01:15" for ffmpeg frame extraction
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CommonOptions {
    pub playlist_mode: String, // "single", "playlist"
    pub playlist_items: Option<String>,
    pub download_sections: Option<String>, // e.g. "*00:00:30-00:01:00"
    pub rate_limit: Option<String>,        // e.g. "5M"
    pub use_aria2c: bool,
    pub restrict_filenames: bool,
    pub proxy: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DownloadRequest {
    pub url: String,
    pub mode: MediaMode,
    pub video: Option<VideoOptions>,
    pub audio: Option<AudioOptions>,
    pub image: Option<ImageOptions>,
    pub common: CommonOptions,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadStartResponse {
    pub job_id: String,
    pub command_preview: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobEvent {
    Status {
        status: String,
        message: String,
    },
    Progress {
        percent: f64,
        speed: String,
        eta: String,
        downloaded: String,
        total: String,
    },
    Log {
        line: String,
    },
    Completed {
        filename: String,
        size_bytes: u64,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct JobSummary {
    pub id: String,
    pub url: String,
    pub status: String,
    pub filename: Option<String>,
    pub size_bytes: Option<u64>,
    pub error: Option<String>,
}

pub fn extract_lang_keys(val: Option<&serde_json::Value>) -> Vec<String> {
    let Some(obj) = val.and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut keys: Vec<String> = obj.keys().cloned().collect();
    keys.sort();
    keys
}

pub fn map_ytdlp_raw(raw: &serde_json::Value, cached: bool) -> InspectResponse {
    let entries_raw = raw
        .get("entries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let is_playlist = !entries_raw.is_empty()
        || raw.get("_type").and_then(|v| v.as_str()) == Some("playlist");

    let entries = entries_raw
        .iter()
        .take(100)
        .map(|e| PlaylistEntry {
            id: e.get("id").and_then(|v| v.as_str()).map(String::from),
            title: e.get("title").and_then(|v| v.as_str()).map(String::from),
            url: e
                .get("webpage_url")
                .or_else(|| e.get("url"))
                .and_then(|v| v.as_str())
                .map(String::from),
            duration: e.get("duration").and_then(|v| v.as_f64()),
        })
        .collect();

    let formats = raw
        .get("formats")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    let format_id = f.get("format_id")?.as_str()?.to_string();
                    let ext = f
                        .get("ext")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    Some(FormatInfo {
                        format_id,
                        ext,
                        resolution: f
                            .get("resolution")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                        width: f
                            .get("width")
                            .and_then(|v| v.as_u64())
                            .map(|n| n as u32),
                        height: f
                            .get("height")
                            .and_then(|v| v.as_u64())
                            .map(|n| n as u32),
                        fps: f.get("fps").and_then(|v| v.as_f64()),
                        vcodec: f.get("vcodec").and_then(|v| v.as_str()).map(String::from),
                        acodec: f.get("acodec").and_then(|v| v.as_str()).map(String::from),
                        filesize: f.get("filesize").and_then(|v| v.as_u64()),
                        filesize_approx: f.get("filesize_approx").and_then(|v| v.as_u64()),
                        tbr: f.get("tbr").and_then(|v| v.as_f64()),
                        abr: f.get("abr").and_then(|v| v.as_f64()),
                        vbr: f.get("vbr").and_then(|v| v.as_f64()),
                        format_note: f
                            .get("format_note")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let thumbnails = raw
        .get("thumbnails")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    let url = t.get("url")?.as_str()?.to_string();
                    Some(ThumbnailInfo {
                        id: t.get("id").and_then(|v| v.as_str()).map(String::from),
                        url,
                        width: t
                            .get("width")
                            .and_then(|v| v.as_u64())
                            .map(|n| n as u32),
                        height: t
                            .get("height")
                            .and_then(|v| v.as_u64())
                            .map(|n| n as u32),
                        resolution: t
                            .get("resolution")
                            .and_then(|v| v.as_str())
                            .map(String::from),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let _unused: HashMap<String, String> = HashMap::new();

    InspectResponse {
        id: raw
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string(),
        title: raw
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Untitled")
            .to_string(),
        uploader: raw
            .get("uploader")
            .or_else(|| raw.get("channel"))
            .and_then(|v| v.as_str())
            .map(String::from),
        duration: raw.get("duration").and_then(|v| v.as_f64()),
        view_count: raw.get("view_count").and_then(|v| v.as_u64()),
        upload_date: raw
            .get("upload_date")
            .and_then(|v| v.as_str())
            .map(String::from),
        thumbnail: raw
            .get("thumbnail")
            .and_then(|v| v.as_str())
            .map(String::from),
        webpage_url: raw
            .get("webpage_url")
            .and_then(|v| v.as_str())
            .map(String::from),
        is_playlist,
        entries,
        formats,
        thumbnails,
        subtitles: extract_lang_keys(raw.get("subtitles")),
        auto_subtitles: extract_lang_keys(raw.get("automatic_captions")),
        cached,
    }
}
