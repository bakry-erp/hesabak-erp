//! Embedded loopback-only HTTP server for the packaged Hesabak UI.
//!
//! The server exposes the bundled frontend on 127.0.0.1:18080 only. It does
//! not proxy requests, resolve remote resources, or expose database commands.
//! All business operations continue through the native Tauri/Rust SQLite layer.

use include_dir::{include_dir, Dir};
use std::io;
use tiny_http::{Header, Response, Server, StatusCode};

static DIST: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../dist");
const LISTEN_ADDRESS: &str = "127.0.0.1:18080";

pub fn start() -> io::Result<()> {
    let server = Server::http(LISTEN_ADDRESS)
        .map_err(|error| io::Error::new(io::ErrorKind::AddrInUse, error.to_string()))?;

    std::thread::Builder::new()
        .name("hesabak-local-ui".to_owned())
        .spawn(move || {
            for request in server.incoming_requests() {
                let response = build_response(request.url(), request.method().as_str());
                if let Err(error) = request.respond(response) {
                    eprintln!("Hesabak local UI response failed: {error}");
                }
            }
        })?;

    Ok(())
}

fn build_response(request_url: &str, method: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    if method != "GET" && method != "HEAD" {
        return Response::from_string("Method Not Allowed").with_status_code(StatusCode(405));
    }

    let raw_path = request_url.split('?').next().unwrap_or("/");
    if raw_path == "/health" {
        return Response::from_string("Hesabak local UI is ready")
            .with_header(header("Content-Type", "text/plain; charset=utf-8"))
            .with_header(header("Cache-Control", "no-store"));
    }

    let decoded = match urlencoding::decode(raw_path) {
        Ok(value) => value.into_owned(),
        Err(_) => return Response::from_string("Bad Request").with_status_code(StatusCode(400)),
    };
    let relative = decoded.trim_start_matches('/');
    if relative.split('/').any(|segment| segment == "." || segment == "..") {
        return Response::from_string("Bad Request").with_status_code(StatusCode(400));
    }

    let candidate = if relative.is_empty() { "index.html" } else { relative };
    let file = DIST
        .get_file(candidate)
        .or_else(|| DIST.get_file("index.html"));

    match file {
        Some(file) => {
            let bytes = if method == "HEAD" { Vec::new() } else { file.contents().to_vec() };
            Response::from_data(bytes)
                .with_header(header("Content-Type", content_type(candidate)))
                .with_header(header("Cache-Control", "no-cache"))
                .with_header(header("X-Content-Type-Options", "nosniff"))
        }
        None => Response::from_string("Hesabak frontend bundle is missing")
            .with_status_code(StatusCode(500)),
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes())
        .expect("static HTTP response header must be valid")
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}
