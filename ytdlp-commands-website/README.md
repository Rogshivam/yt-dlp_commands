# yt-dlp Wrapper (Rust Backend)

A lightweight, **zero-dependency Rust** web wrapper around `yt-dlp` covering:

- **Audio downloads** — best original audio, high-quality MP3 (`--audio-quality 0`), MP3 with embedded thumbnail & metadata (`--embed-thumbnail --add-metadata`), single video or playlist, custom save folder.
- **Video-only downloads** — `144p` through `2160p (4K)` with flexible (`<=`) or exact (`=`) height matching, `bv*` best video-only, resume (`-c`), `--no-playlist`, playlist numbering, and custom destination folder (`-P`).
- **Format inspection** — run `yt-dlp -F` before downloading to see available resolutions and streams.
- **Live streaming output** — executes `yt-dlp` safely with OS argument arrays (no shell) and streams progress/logs to the browser via Server-Sent Events (SSE).
- **PowerShell command builder** — always displays the equivalent copy-ready Windows PowerShell command and folder creation helper (`New-Item -ItemType Directory -Force`).

## Requirements

- [Rust / Cargo](https://rustup.rs/) (edition 2021, no external crates needed)
- `yt-dlp` (on `PATH`, in `~/.local/bin/yt-dlp`, or `yt-dlp.exe` next to the binary)
- `ffmpeg` (required for MP3 conversion and embedding thumbnails)

### Windows install (PowerShell)

```powershell
winget install yt-dlp.yt-dlp
winget install Gyan.FFmpeg
```

## Run

```bash
cargo run
```

Then open `http://127.0.0.1:8080`.

To use a different port:

```bash
PORT=9090 cargo run
```

To build a standalone release binary (the frontend in `static/` is embedded via `include_str!`):

```bash
cargo build --release
```

## API Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/` | Serves the embedded web UI |
| `GET` | `/api/status` | Reports `yt-dlp` / `ffmpeg` availability and default download directory |
| `POST` | `/api/formats` | Runs `yt-dlp -F -- <url>` and returns stdout/stderr |
| `POST` | `/api/download` | Validates options, runs `yt-dlp --newline`, and streams SSE events (`command`, `log`, `done`) |

## Project Structure

```text
ytdlp-wrapper/
├── Cargo.toml
├── README.md
├── src/
│   ├── main.rs     # Zero-dependency HTTP/1.1 + SSE server & static asset embedding
│   ├── ytdlp.rs    # Validation, tool detection, and safe yt-dlp argument builder
│   └── json.rs     # Minimal JSON parser & escaper
└── static/
    ├── index.html  # Web UI (Audio, Video Only, List Formats, Setup/Reference guide)
    ├── styles.css
    └── app.js      # Live Rust API client + PowerShell command builder
```

## Tests

```bash
cargo test
```
