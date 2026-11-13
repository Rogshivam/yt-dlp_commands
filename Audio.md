# yt-dlp: Easy Audio Download Guide

This guide shows how to download audio from YouTube using `yt-dlp`.

All commands below are for **Windows PowerShell**.

## 1. Install the tools

Open PowerShell and install yt-dlp:

``` powershell
winget install yt-dlp.yt-dlp
```

Install FFmpeg:

``` powershell
winget install Gyan.FFmpeg
```

Close and reopen PowerShell, then check that both tools work:

``` powershell
yt-dlp --version
ffmpeg -version
```

## 2. Download audio in the best original quality

Replace `VIDEO_URL` with your YouTube link:

``` powershell
yt-dlp -f "bestaudio/best" -x "VIDEO_URL"
```

This downloads the best audio available and extracts it without asking
yt-dlp to convert it to MP3.

## 3. Download as MP3

``` powershell
yt-dlp -f "bestaudio/best" -x --audio-format mp3 --audio-quality 0 "VIDEO_URL"
```

This converts the downloaded audio to high-quality MP3.

## 4. Download MP3 with the video thumbnail (cover picture)

**Recommended command:**

``` powershell
yt-dlp -f "bestaudio/best" -x --audio-format mp3 --audio-quality 0 --embed-thumbnail --add-metadata "VIDEO_URL"
```

It downloads the audio, converts it to MP3, and adds the YouTube
thumbnail as cover artwork when supported.

## 5. Choose where to save the audio

For example, save the file in `D:\Music`:

``` powershell
yt-dlp -f "bestaudio/best" -x --audio-format mp3 --audio-quality 0 --embed-thumbnail --add-metadata -o "D:/Music/%(title)s.%(ext)s" "VIDEO_URL"
```

Create the folder first if it does not exist:

``` powershell
New-Item -ItemType Directory -Force "D:\Music"
```

## 6. Download a playlist as MP3

``` powershell
yt-dlp -f "bestaudio/best" -x --audio-format mp3 --audio-quality 0 --embed-thumbnail --add-metadata -o "D:/Music/%(playlist_title)s/%(playlist_index)02d - %(title)s.%(ext)s" "PLAYLIST_URL"
```

Replace `PLAYLIST_URL` with the playlist link.

## 7. Useful commands

  Command                   What it does
  ------------------------- -----------------------------------
  `yt-dlp --version`        Check yt-dlp version
  `yt-dlp -F "VIDEO_URL"`   Show available formats
  `yt-dlp -U`               Update yt-dlp (standalone builds)
  `ffmpeg -version`         Check FFmpeg installation

If you installed yt-dlp with winget, update it with:

``` powershell
winget upgrade yt-dlp.yt-dlp
```

## Which command should I use?

  What you want                    Use
  -------------------------------- -----------
  Best original audio              Section 2
  High-quality MP3                 Section 3
  MP3 with YouTube cover picture   Section 4
  Save in a specific folder        Section 5
  Download a playlist              Section 6

## Important notes

-   Replace `VIDEO_URL` or `PLAYLIST_URL` with your actual link.
-   FFmpeg is required for extracting and converting audio and embedding
    cover art.
-   MP3 conversion is lossy. `--audio-quality 0` gives a high-quality
    MP3 encode, but cannot improve the original source.
-   Converting audio to FLAC or WAV does not restore quality lost in the
    original source.
-   Download only content you have permission or legal rights to
    download.
