# yt-dlp – YouTube Video & Thumbnail Downloader

A beginner-friendly guide to downloading YouTube videos, long-duration videos, thumbnails, and playlists using **yt-dlp** on Windows PowerShell.

## 1. What is yt-dlp?

[yt-dlp](https://github.com/yt-dlp/yt-dlp) is a free, open-source command-line program that downloads videos and other supported media from YouTube and many other websites.

### Features

- Download videos in the best available quality.
- Download long-duration videos (including 10-hour videos).
- Download video thumbnails.
- Download videos and thumbnails together.
- Download entire playlists.
- Resume interrupted downloads.
- Choose a custom download directory.

## 2. Requirements

| Software | Purpose |
|---|---|
| Windows 10/11 | Operating system |
| yt-dlp | Video downloader |
| FFmpeg | Merging separate video and audio streams |
| PowerShell | Running commands |

### Install yt-dlp

1. Visit the [latest yt-dlp release](https://github.com/yt-dlp/yt-dlp/releases/latest).
2. Download `yt-dlp.exe`.
3. Place it in your working directory.

Example directory:

```text
C:\Users\shiva\OneDrive\Pictures\Documents\systemdesing\
```

### Install FFmpeg

Download FFmpeg from [ffmpeg.org](https://ffmpeg.org/download.html), install it, and make sure its `bin` directory is added to your Windows PATH.

Verify both tools:

```powershell
ffmpeg -version
.\yt-dlp --version
```

## 3. Open PowerShell in Your Working Directory

```powershell
cd "C:\Users\shiva\OneDrive\Pictures\Documents\systemdesing"
```

**Important:** PowerShell does not automatically run programs from the current directory. Use `.\yt-dlp` rather than `yt-dlp` when the executable is in the current folder.

## 4. Download YouTube Videos

### Best available quality

```powershell
.\yt-dlp -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

This selects the best available video and audio streams and asks FFmpeg to merge them into an MP4 container when separate streams are downloaded.

### Prefer MP4 video and M4A audio

```powershell
.\yt-dlp -f "bestvideo[ext=mp4]+bestaudio[ext=m4a]/best[ext=mp4]" "VIDEO_URL"
```

### Example

```powershell
.\yt-dlp -f "bv*+ba/b" --merge-output-format mp4 "https://youtu.be/SqcXvc3ZmRU"
```

## 5. Download Long Videos (10 Hours or More)

yt-dlp does not need a special mode for a 10-hour video. Use the same format-selection command, with continuation enabled:

```powershell
.\yt-dlp -c -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

| Option | Meaning |
|---|---|
| `-c` | Continue a partially downloaded file when possible |
| `-f "bv*+ba/b"` | Select the best available video and audio, with a fallback |
| `--merge-output-format mp4` | Use MP4 as the merge container |

**Before downloading:** Check that you have enough free disk space and a reliable internet connection. A long video can take considerable time and storage. The final file size depends on its resolution, bitrate, codec, and duration.

## 6. Download a Video Thumbnail (Photo)

### Download the thumbnail only

```powershell
.\yt-dlp --write-thumbnail --skip-download "VIDEO_URL"
```

### Download all available thumbnail formats

```powershell
.\yt-dlp --write-all-thumbnails --skip-download "VIDEO_URL"
```

### Download the video and its thumbnail

```powershell
.\yt-dlp --write-thumbnail -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

**Note:** These options download the video's thumbnail, not every photograph or image shown within the video.

## 7. Download Entire Playlists

```powershell
.\yt-dlp -f "bv*+ba/b" --merge-output-format mp4 "PLAYLIST_URL"
```

Download playlist thumbnails and metadata too:

```powershell
.\yt-dlp --write-thumbnail --write-info-json -f "bv*+ba/b" "PLAYLIST_URL"
```

## 8. Choose a Download Location

### Save to a specific folder

```powershell
.\yt-dlp -P "D:\Downloads\YouTube" -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

### Use the video title as the filename

```powershell
.\yt-dlp -P "D:\Downloads\YouTube" -o "%(title)s.%(ext)s" -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

## 9. Useful Commands

| Task | Command |
|---|---|
| Check yt-dlp version | `.\yt-dlp --version` |
| Update yt-dlp executable | `.\yt-dlp -U` |
| List available formats | `.\yt-dlp -F "VIDEO_URL"` |
| Download best available quality | `.\yt-dlp -f "bv*+ba/b" "VIDEO_URL"` |
| Download thumbnail only | `.\yt-dlp --write-thumbnail --skip-download "VIDEO_URL"` |
| Download metadata only | `.\yt-dlp --write-info-json --skip-download "VIDEO_URL"` |
| Continue an interrupted download | `.\yt-dlp -c "VIDEO_URL"` |

## 10. Troubleshooting

### `yt-dlp` is not recognized

If PowerShell reports that `yt-dlp` is not recognized, and `yt-dlp.exe` is in the current directory, run it with:

```powershell
.\yt-dlp --version
```

Alternatively, add the directory containing `yt-dlp.exe` to your Windows PATH.

### Video and audio are not merging

Install FFmpeg and ensure its `bin` directory is in PATH. Check that PowerShell can find it:

```powershell
ffmpeg -version
```

### Download was interrupted

Run the same command again with `-c`:

```powershell
.\yt-dlp -c -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

### Not enough storage

Check the free space on the destination drive. Use `-P` to save the download to a drive with more space.

## 11. Example Workflow: Download a 10-Hour Video

**Step 1 – Open PowerShell and go to the folder:**

```powershell
cd "C:\Users\shiva\OneDrive\Pictures\Documents\systemdesing"
```

**Step 2 – Start the download:**

```powershell
.\yt-dlp -c -f "bv*+ba/b" --merge-output-format mp4 "VIDEO_URL"
```

Replace `VIDEO_URL` with the YouTube video URL.

**Step 3 – Let the download and merge finish.**

**Step 4 – Find the downloaded file** in the current directory, unless you selected another destination with `-P`.

## 12. Official Resources

- [yt-dlp GitHub repository](https://github.com/yt-dlp/yt-dlp)
- [yt-dlp usage and options](https://github.com/yt-dlp/yt-dlp#usage-and-options)
- [FFmpeg official website](https://ffmpeg.org/)
- [FFmpeg downloads](https://ffmpeg.org/download.html)

---

**Disclaimer:** Use yt-dlp responsibly. Respect copyright, website terms, and content owners' permissions. Download only content you are authorized to save.
