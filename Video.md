# yt-dlp — Download YouTube Videos by Resolution (Video Only)

A beginner-friendly guide to downloading **video without audio** using `yt-dlp` on Windows PowerShell.

This guide covers 144p, 240p, 360p, 480p, 720p, 1080p, 1440p (2K), and 2160p (4K).

---

## 1. What does video resolution mean?

The number tells you how many pixels tall the video is. A larger number usually means a sharper picture, but it also usually needs more storage and bandwidth.

| Resolution | Common name | Typical use |
|---|---|---|
| 144p | Very low | Very small files; poor picture quality |
| 240p | Low | Small files; basic viewing |
| 360p | Standard | Lower-quality viewing |
| 480p | SD | Reasonable quality on small screens |
| 720p | HD | Good quality |
| 1080p | Full HD (FHD) | Sharp quality for most screens |
| 1440p | 2K / QHD | Higher detail |
| 2160p | 4K / UHD | Very high detail; large files |

**Important:** YouTube does not provide every resolution for every video. The available choices depend on the video that was uploaded.

## 2. Before you start

You need:

- `yt-dlp.exe`
- Windows PowerShell
- A download folder on a drive with enough free space

Open PowerShell in the folder containing `yt-dlp.exe`.

In PowerShell, run:

```powershell
.\yt-dlp --version
```

If your executable is named `yt-dlp.exe`, `.\yt-dlp.exe --version` also works.

## 3. Check which resolutions are available

Before downloading, list the formats for a video:

```powershell
.\yt-dlp -F "VIDEO_URL"
```

Replace `VIDEO_URL` with the YouTube video link.

Look at the **RESOLUTION** column. You may see entries such as 480p, 720p, 1080p, or 2160p.

Some entries are video-only formats. This guide intentionally downloads video-only streams, without an audio track.

## 4. Download video only at an exact resolution

Use the command for the resolution you want. Replace `VIDEO_URL` with your link.

### 144p

```powershell
.\yt-dlp -f "bv*[height=144]" "VIDEO_URL"
```

### 240p

```powershell
.\yt-dlp -f "bv*[height=240]" "VIDEO_URL"
```

### 360p

```powershell
.\yt-dlp -f "bv*[height=360]" "VIDEO_URL"
```

### 480p

```powershell
.\yt-dlp -f "bv*[height=480]" "VIDEO_URL"
```

### 720p (HD)

```powershell
.\yt-dlp -f "bv*[height=720]" "VIDEO_URL"
```

### 1080p (Full HD)

```powershell
.\yt-dlp -f "bv*[height=1080]" "VIDEO_URL"
```

### 1440p (2K / QHD)

```powershell
.\yt-dlp -f "bv*[height=1440]" "VIDEO_URL"
```

### 2160p (4K / UHD)

```powershell
.\yt-dlp -f "bv*[height=2160]" "VIDEO_URL"
```

These commands request an **exact height**. If the video does not have that resolution, yt-dlp may report that no matching format is available.

## 5. Choose the best available quality up to a limit

If you want a maximum resolution but are happy to accept a lower one when the exact resolution is unavailable, use `<=`.

| Maximum quality | Command |
|---|---|
| Up to 480p | `.\yt-dlp -f "bv*[height<=480]" "VIDEO_URL"` |
| Up to 720p | `.\yt-dlp -f "bv*[height<=720]" "VIDEO_URL"` |
| Up to 1080p | `.\yt-dlp -f "bv*[height<=1080]" "VIDEO_URL"` |
| Up to 1440p | `.\yt-dlp -f "bv*[height<=1440]" "VIDEO_URL"` |
| Up to 2160p (4K) | `.\yt-dlp -f "bv*[height<=2160]" "VIDEO_URL"` |

For example, this command chooses the best available video-only format at or below 1080p:

```powershell
.\yt-dlp -f "bv*[height<=1080]" "VIDEO_URL"
```

## 6. Download the best video-only quality available

If you do not want to choose a resolution:

```powershell
.\yt-dlp -f "bv*" "VIDEO_URL"
```

This selects the best available video-only format. It does **not** download audio.

## 7. Save videos to a chosen folder

Use `-P` to set the destination folder.

Example for a drive named `X:`:

```powershell
New-Item -ItemType Directory -Force "X:\YouTube\Videos"
```

Then download a 1080p video-only stream into that folder:

```powershell
.\yt-dlp -f "bv*[height<=1080]" -P "X:\YouTube\Videos" -o "%(title)s.%(ext)s" "VIDEO_URL"
```

Replace `X:` with a drive letter that actually exists on your computer and has enough free space.

## 8. Download a playlist — video only

This example downloads the best video-only quality up to 1080p for every video in a playlist:

```powershell
.\yt-dlp -f "bv*[height<=1080]" -P "X:\YouTube\Videos" -o "%(playlist_index)02d - %(title)s.%(ext)s" "PLAYLIST_URL"
```

To request exact 1080p for every playlist item instead:

```powershell
.\yt-dlp -f "bv*[height=1080]" -P "X:\YouTube\Videos" -o "%(playlist_index)02d - %(title)s.%(ext)s" "PLAYLIST_URL"
```

Replace `PLAYLIST_URL` with the playlist link and `X:` with your actual destination drive.

## 9. Useful options

| Option | Meaning |
|---|---|
| `-f "bv*"` | Best video-only format |
| `height=1080` | Exactly 1080 pixels high |
| `height<=1080` | 1080p or lower; choose the best available |
| `-F` | List available formats |
| `-P "FOLDER"` | Choose the download folder |
| `-o "TEMPLATE"` | Set the output filename |
| `-c` | Continue/resume a partially downloaded file |
| `--no-playlist` | Download only the video if a video link belongs to a playlist |

Example with resume enabled:

```powershell
.\yt-dlp -c -f "bv*[height<=1080]" -P "X:\YouTube\Videos" "VIDEO_URL"
```

## 10. Important: video only means no sound

The selector `bv*` means **best video-only format**. The downloaded file will not contain an audio track.

- Use `bv*` when you want picture only.
- Do not add `+ba` when you want video only.
- Do not add `--merge-output-format` for a simple video-only download.
- Some video formats may not play in every media player. VLC is a useful player to try.

## 11. Troubleshooting

### Requested resolution is unavailable

First check the video's formats:

```powershell
.\yt-dlp -F "VIDEO_URL"
```

Then use a maximum-resolution selector, for example:

```powershell
.\yt-dlp -f "bv*[height<=1080]" "VIDEO_URL"
```

### Not enough disk space

Check available drives:

```powershell
Get-PSDrive -PSProvider FileSystem
```

Choose a drive with enough free space. Higher resolutions, especially 1440p and 4K, can require much more storage.

**For this guide's example commands, `X:` is only a placeholder.** Do not copy it unchanged unless your computer really has an `X:` drive.

### YouTube extraction warning about JavaScript

If yt-dlp warns that no supported JavaScript runtime is installed, install a supported runtime such as Deno and restart PowerShell. This warning is separate from disk-space or destination-folder errors.

---

## Quick reference

Copy the command for the quality you want and replace `VIDEO_URL`.

```powershell
# 480p video only
.\yt-dlp -f "bv*[height=480]" "VIDEO_URL"

# 720p video only
.\yt-dlp -f "bv*[height=720]" "VIDEO_URL"

# 1080p video only
.\yt-dlp -f "bv*[height=1080]" "VIDEO_URL"

# Best available video-only quality up to 1080p
.\yt-dlp -f "bv*[height<=1080]" "VIDEO_URL"

# Best video-only quality available
.\yt-dlp -f "bv*" "VIDEO_URL"

# List available formats
.\yt-dlp -F "VIDEO_URL"
```

**Remember:** Exact-resolution commands only work when that resolution is available for the video. The `height<=...` version is more flexible.
