mod json;
mod ytdlp;

use std::collections::HashMap;
use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

const INDEX_HTML: &str = include_str!("../static/index.html");
const STYLES_CSS: &str = include_str!("../static/styles.css");
const APP_JS: &str = include_str!("../static/app.js");
const MAX_BODY_BYTES: usize = 64 * 1024;

struct HttpRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn main() {
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let bind_addr = format!("127.0.0.1:{}", port);

    let listener = TcpListener::bind(&bind_addr).unwrap_or_else(|e| {
        eprintln!("Failed to bind {}: {}", bind_addr, e);
        std::process::exit(1);
    });

    println!("yt-dlp wrapper server running at http://{}", bind_addr);

    let status = ytdlp::probe_status();
    if status.ytdlp.installed {
        println!("  yt-dlp : {} ({})", status.ytdlp.version, status.ytdlp.bin);
    } else {
        println!("  yt-dlp : NOT FOUND (install it or place yt-dlp.exe next to this binary)");
    }
    if status.ffmpeg.installed {
        println!("  ffmpeg : {}", status.ffmpeg.version);
    } else {
        println!("  ffmpeg : NOT FOUND (needed for MP3 conversion and cover art)");
    }
    println!("  default download dir: {}", status.default_download_dir);

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                thread::spawn(|| {
                    if let Err(err) = handle_connection(stream) {
                        eprintln!("Request error: {}", err);
                    }
                });
            }
            Err(e) => eprintln!("Accept error: {}", e),
        }
    }
}

fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpRequest>, String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    let bytes_read = reader
        .read_line(&mut request_line)
        .map_err(|e| e.to_string())?;
    if bytes_read == 0 {
        return Ok(None);
    }

    let mut line_parts = request_line.trim_end().split_whitespace();
    let method = line_parts
        .next()
        .ok_or_else(|| "Malformed HTTP request line".to_string())?
        .to_string();
    let raw_target = line_parts
        .next()
        .ok_or_else(|| "Missing request path".to_string())?;
    let path = raw_target
        .split('?')
        .next()
        .unwrap_or("/")
        .to_string();

    let mut headers: HashMap<String, String> = HashMap::new();
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, val)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), val.trim().to_string());
        }
    }

    let content_length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_length > MAX_BODY_BYTES {
        return Err("Request body too large".into());
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    }

    Ok(Some(HttpRequest { method, path, body }))
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(), String> {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())
}

fn write_json_error(stream: &mut TcpStream, status: &str, message: &str) -> Result<(), String> {
    let body = format!(
        "{{\"ok\":false,\"error\":{}}}",
        json::quote(message)
    );
    write_response(stream, status, "application/json; charset=utf-8", body.as_bytes())
}

fn write_sse_event(stream: &mut TcpStream, event: &str, data_json: &str) -> Result<(), String> {
    let frame = format!("event: {}\ndata: {}\n\n", event, data_json);
    stream.write_all(frame.as_bytes()).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())
}

fn handle_connection(mut stream: TcpStream) -> Result<(), String> {
    let Some(req) = read_http_request(&mut stream)? else {
        return Ok(());
    };

    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => {
            write_response(&mut stream, "200 OK", "text/html; charset=utf-8", INDEX_HTML.as_bytes())
        }
        ("GET", "/styles.css") => {
            write_response(&mut stream, "200 OK", "text/css; charset=utf-8", STYLES_CSS.as_bytes())
        }
        ("GET", "/app.js") => write_response(
            &mut stream,
            "200 OK",
            "application/javascript; charset=utf-8",
            APP_JS.as_bytes(),
        ),
        ("GET", "/api/status") => {
            let status = ytdlp::probe_status();
            let body = ytdlp::status_to_json(&status);
            write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
        ("POST", "/api/formats") => handle_formats(&mut stream, &req.body),
        ("POST", "/api/download") => handle_download(&mut stream, &req.body),
        _ => write_json_error(&mut stream, "404 Not Found", "Route not found"),
    }
}

fn handle_formats(stream: &mut TcpStream, body: &[u8]) -> Result<(), String> {
    let body_str = std::str::from_utf8(body).map_err(|_| "Body must be UTF-8".to_string())?;
    let map = match json::parse_flat_object(body_str) {
        Ok(m) => m,
        Err(e) => return write_json_error(stream, "400 Bad Request", &e),
    };

    let raw_url = map.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let url = match ytdlp::validate_url(raw_url) {
        Ok(u) => u,
        Err(e) => return write_json_error(stream, "400 Bad Request", &e),
    };

    let Some(bin) = ytdlp::find_ytdlp_bin() else {
        return write_json_error(
            stream,
            "503 Service Unavailable",
            "yt-dlp was not found on this machine. Install it first or place yt-dlp.exe next to the server.",
        );
    };

    let args = vec!["-F".to_string(), "--".to_string(), url];
    let display_cmd = ytdlp::format_display_command(&bin, &args);

    let output = match Command::new(&bin).args(&args).output() {
        Ok(o) => o,
        Err(e) => {
            return write_json_error(
                stream,
                "500 Internal Server Error",
                &format!("Failed to launch yt-dlp: {}", e),
            );
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let exit_code = output.status.code().unwrap_or(-1);
    let ok = output.status.success();

    let resp = format!(
        "{{\"ok\":{},\"command\":{},\"exitCode\":{},\"stdout\":{},\"stderr\":{}}}",
        ok,
        json::quote(&display_cmd),
        exit_code,
        json::quote(&stdout),
        json::quote(&stderr),
    );
    write_response(stream, "200 OK", "application/json; charset=utf-8", resp.as_bytes())
}

fn handle_download(stream: &mut TcpStream, body: &[u8]) -> Result<(), String> {
    let body_str = std::str::from_utf8(body).map_err(|_| "Body must be UTF-8".to_string())?;
    let map = match json::parse_flat_object(body_str) {
        Ok(m) => m,
        Err(e) => return write_json_error(stream, "400 Bad Request", &e),
    };

    let req = match ytdlp::parse_download_request(&map) {
        Ok(r) => r,
        Err(e) => return write_json_error(stream, "400 Bad Request", &e),
    };

    let Some(bin) = ytdlp::find_ytdlp_bin() else {
        return write_json_error(
            stream,
            "503 Service Unavailable",
            "yt-dlp was not found on this machine. Install it first or place yt-dlp.exe next to the server.",
        );
    };

    let folder = match ytdlp::resolve_target_folder(&req.folder) {
        Ok(f) => f,
        Err(e) => return write_json_error(stream, "400 Bad Request", &e),
    };

    let args = ytdlp::build_download_args(&req, &folder);
    let display_cmd = ytdlp::format_display_command(&bin, &args);

    let mut child = match Command::new(&bin)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return write_json_error(
                stream,
                "500 Internal Server Error",
                &format!("Failed to start yt-dlp: {}", e),
            );
        }
    };

    // Start SSE stream response
    let sse_header = concat!(
        "HTTP/1.1 200 OK\r\n",
        "Content-Type: text/event-stream; charset=utf-8\r\n",
        "Cache-Control: no-cache\r\n",
        "X-Content-Type-Options: nosniff\r\n",
        "Connection: close\r\n\r\n"
    );
    stream
        .write_all(sse_header.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let start_payload = format!(
        "{{\"command\":{},\"folder\":{}}}",
        json::quote(&display_cmd),
        json::quote(&folder.to_string_lossy())
    );
    let _ = write_sse_event(stream, "command", &start_payload);

    let (tx, rx) = mpsc::channel::<(&'static str, String)>();

    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if tx_out.send(("stdout", line)).is_err() {
                    break;
                }
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if tx_err.send(("stderr", line)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);

    let mut client_gone = false;
    while let Ok((kind, line)) = rx.recv() {
        let payload = format!(
            "{{\"stream\":{},\"line\":{}}}",
            json::quote(kind),
            json::quote(&line)
        );
        if write_sse_event(stream, "log", &payload).is_err() {
            client_gone = true;
            break;
        }
    }

    if client_gone {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(());
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    let done_payload = format!(
        "{{\"ok\":{},\"exitCode\":{},\"folder\":{}}}",
        status.success(),
        status.code().unwrap_or(-1),
        json::quote(&folder.to_string_lossy())
    );
    let _ = write_sse_event(stream, "done", &done_payload);
    Ok(())
}
