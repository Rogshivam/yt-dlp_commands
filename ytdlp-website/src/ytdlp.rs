use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::json::{self, JsonValue};

#[derive(Debug, Clone)]
pub struct ToolStatus {
    pub installed: bool,
    pub version: String,
    pub bin: String,
}

#[derive(Debug, Clone)]
pub struct SystemStatus {
    pub ytdlp: ToolStatus,
    pub ffmpeg: ToolStatus,
    pub default_download_dir: String,
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub mode: String,         // "audio" | "video"
    pub url: String,
    pub is_playlist: bool,
    pub audio_preset: String, // "original" | "mp3" | "mp3-cover"
    pub audio_embed_thumb: bool,
    pub audio_add_metadata: bool,
    pub no_playlist: bool,
    pub video_res: String,    // "best" | "144".."2160"
    pub video_match: String,  // "<=" | "="
    pub resume: bool,
    pub folder: String,
}

pub fn validate_url(raw: &str) -> Result<String, String> {
    let url = raw.trim();
    if url.is_empty() {
        return Err("Please enter a YouTube URL.".into());
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("URL must start with http:// or https://.".into());
    }
    if url.chars().any(|c| c.is_control()) {
        return Err("URL contains invalid control characters.".into());
    }
    Ok(url.to_string())
}

pub fn parse_download_request(map: &HashMap<String, JsonValue>) -> Result<DownloadRequest, String> {
    let mode = map
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("audio")
        .to_string();
    if mode != "audio" && mode != "video" {
        return Err("Mode must be 'audio' or 'video'.".into());
    }

    let raw_url = map.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let url = validate_url(raw_url)?;

    let target = map.get("target").and_then(|v| v.as_str()).unwrap_or("single");
    let is_playlist = target == "playlist";

    let audio_preset = map
        .get("audioPreset")
        .and_then(|v| v.as_str())
        .unwrap_or("mp3-cover")
        .to_string();
    if !matches!(audio_preset.as_str(), "original" | "mp3" | "mp3-cover") {
        return Err("Invalid audioPreset value.".into());
    }

    let audio_embed_thumb = map
        .get("audioEmbedThumb")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let audio_add_metadata = map
        .get("audioAddMetadata")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let no_playlist = map
        .get("noPlaylist")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let video_res = map
        .get("videoRes")
        .and_then(|v| v.as_str())
        .unwrap_or("1080")
        .to_string();
    if !matches!(
        video_res.as_str(),
        "best" | "144" | "240" | "360" | "480" | "720" | "1080" | "1440" | "2160"
    ) {
        return Err("Invalid videoRes value.".into());
    }

    let video_match = map
        .get("videoMatch")
        .and_then(|v| v.as_str())
        .unwrap_or("<=")
        .to_string();
    if video_match != "<=" && video_match != "=" {
        return Err("Invalid videoMatch value.".into());
    }

    let resume = map
        .get("resume")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let folder = map
        .get("folder")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if folder.chars().any(|c| c.is_control()) {
        return Err("Folder path contains invalid control characters.".into());
    }

    Ok(DownloadRequest {
        mode,
        url,
        is_playlist,
        audio_preset,
        audio_embed_thumb,
        audio_add_metadata,
        no_playlist,
        video_res,
        video_match,
        resume,
        folder,
    })
}

pub fn default_download_dir() -> PathBuf {
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join("Downloads").join("yt-dlp");
    }
    PathBuf::from("downloads")
}

pub fn find_ytdlp_bin() -> Option<String> {
    let mut candidates: Vec<String> = vec![
        "yt-dlp".into(),
        ".\\yt-dlp.exe".into(),
        "./yt-dlp".into(),
        "yt-dlp.exe".into(),
    ];
    if let Some(home) = env::var_os("HOME") {
        let local_bin = Path::new(&home).join(".local").join("bin").join("yt-dlp");
        if local_bin.exists() {
            candidates.push(local_bin.to_string_lossy().to_string());
        }
    }

    for candidate in candidates {
        if let Ok(output) = Command::new(&candidate)
            .arg("--version")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if output.status.success() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn probe_status() -> SystemStatus {
    let ytdlp = match find_ytdlp_bin() {
        Some(bin) => {
            let version = Command::new(&bin)
                .arg("--version")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default();
            ToolStatus {
                installed: true,
                version,
                bin,
            }
        }
        None => ToolStatus {
            installed: false,
            version: String::new(),
            bin: String::new(),
        },
    };

    let ffmpeg = match Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    {
        Ok(o) if o.status.success() => {
            let first_line = String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("installed")
                .trim()
                .to_string();
            ToolStatus {
                installed: true,
                version: first_line,
                bin: "ffmpeg".into(),
            }
        }
        _ => ToolStatus {
            installed: false,
            version: String::new(),
            bin: String::new(),
        },
    };

    SystemStatus {
        ytdlp,
        ffmpeg,
        default_download_dir: default_download_dir().to_string_lossy().to_string(),
    }
}

pub fn status_to_json(status: &SystemStatus) -> String {
    format!(
        "{{\"ytdlp\":{{\"installed\":{},\"version\":{},\"bin\":{}}},\"ffmpeg\":{{\"installed\":{},\"version\":{}}},\"defaultDownloadDir\":{}}}",
        status.ytdlp.installed,
        json::quote(&status.ytdlp.version),
        json::quote(&status.ytdlp.bin),
        status.ffmpeg.installed,
        json::quote(&status.ffmpeg.version),
        json::quote(&status.default_download_dir),
    )
}

/// Resolves and creates the destination folder safely.
pub fn resolve_target_folder(requested: &str) -> Result<PathBuf, String> {
    let target = if requested.trim().is_empty() {
        default_download_dir()
    } else {
        let expanded = expand_user_prefix(requested.trim());
        PathBuf::from(expanded)
    };

    fs::create_dir_all(&target)
        .map_err(|e| format!("Could not create download folder '{}': {}", target.display(), e))?;

    Ok(target)
}

fn expand_user_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
            return PathBuf::from(home)
                .join(rest)
                .to_string_lossy()
                .to_string();
        }
    }
    path.to_string()
}

/// Builds the exact yt-dlp OS arguments (no shell involved).
pub fn build_download_args(req: &DownloadRequest, folder: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec!["--newline".into()];

    if req.mode == "audio" {
        args.push("-f".into());
        args.push("bestaudio/best".into());
        args.push("-x".into());

        if req.audio_preset != "original" {
            args.push("--audio-format".into());
            args.push("mp3".into());
            args.push("--audio-quality".into());
            args.push("0".into());
        }

        if req.audio_embed_thumb {
            args.push("--embed-thumbnail".into());
        }
        if req.audio_add_metadata {
            args.push("--add-metadata".into());
        }
        if !req.is_playlist && req.no_playlist {
            args.push("--no-playlist".into());
        }

        let template = if req.is_playlist {
            "%(playlist_title)s/%(playlist_index)02d - %(title)s.%(ext)s"
        } else {
            "%(title)s.%(ext)s"
        };
        args.push("-P".into());
        args.push(folder.to_string_lossy().to_string());
        args.push("-o".into());
        args.push(template.into());
    } else {
        if req.resume {
            args.push("-c".into());
        }

        args.push("-f".into());
        if req.video_res == "best" {
            args.push("bv*".into());
        } else {
            args.push(format!("bv*[height{}{}]", req.video_match, req.video_res));
        }

        if !req.is_playlist && req.no_playlist {
            args.push("--no-playlist".into());
        }

        let template = if req.is_playlist {
            "%(playlist_index)02d - %(title)s.%(ext)s"
        } else {
            "%(title)s.%(ext)s"
        };
        args.push("-P".into());
        args.push(folder.to_string_lossy().to_string());
        args.push("-o".into());
        args.push(template.into());
    }

    args.push("--".into());
    args.push(req.url.clone());
    args
}

/// Formats an argv list for display in logs.
pub fn format_display_command(bin: &str, args: &[String]) -> String {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(bin.to_string());
    for a in args {
        if a.contains(' ') || a.contains('*') || a.contains('[') || a.contains('%') {
            parts.push(format!("\"{}\"", a.replace('"', "\\\"")));
        } else {
            parts.push(a.clone());
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_audio_mp3_cover_args() {
        let req = DownloadRequest {
            mode: "audio".into(),
            url: "https://www.youtube.com/watch?v=abc".into(),
            is_playlist: false,
            audio_preset: "mp3-cover".into(),
            audio_embed_thumb: true,
            audio_add_metadata: true,
            no_playlist: false,
            video_res: "1080".into(),
            video_match: "<=".into(),
            resume: false,
            folder: String::new(),
        };
        let args = build_download_args(&req, Path::new("/tmp/music"));
        assert!(args.contains(&"bestaudio/best".to_string()));
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--add-metadata".to_string()));
        assert!(args.contains(&"--".to_string()));
    }

    #[test]
    fn builds_video_only_selector() {
        let req = DownloadRequest {
            mode: "video".into(),
            url: "https://www.youtube.com/watch?v=abc".into(),
            is_playlist: true,
            audio_preset: "original".into(),
            audio_embed_thumb: false,
            audio_add_metadata: false,
            no_playlist: true,
            video_res: "1080".into(),
            video_match: "<=".into(),
            resume: true,
            folder: String::new(),
        };
        let args = build_download_args(&req, Path::new("/tmp/vid"));
        assert!(args.contains(&"-c".to_string()));
        assert!(args.contains(&"bv*[height<=1080]".to_string()));
        assert!(!args.contains(&"--no-playlist".to_string()));
        assert!(args.contains(&"%(playlist_index)02d - %(title)s.%(ext)s".to_string()));
    }

    #[test]
    fn rejects_non_http_url() {
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("--exec whoami").is_err());
        assert!(validate_url("https://youtu.be/dQw4w9WgXcQ").is_ok());
    }
}
