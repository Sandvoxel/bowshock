#![cfg(feature = "server")]

use bowshock_parts::update::{check, download, Manifest, UpdateError};
use bowshock_parts::Catalog;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

const BIN: &[u8] = include_bytes!("fixtures/mini_catalog.bin");
const JSON: &[u8] = include_bytes!("fixtures/mini_catalog.json");
const T: Duration = Duration::from_secs(5);

/// Serves `manifest` and the fixture binary until the process ends; returns the base URL.
fn serve(manifest: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]);
            let path = request.split_whitespace().nth(1).unwrap_or("");
            let (status, body): (&str, &[u8]) = match path {
                "/manifest.json" => ("200 OK", manifest.as_bytes()),
                "/parts.bin" => ("200 OK", BIN),
                _ => ("404 Not Found", b"no"),
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
        }
    });
    base
}

fn manifest_json(generated: &str) -> String {
    serde_json::to_string(&Manifest { generated: generated.into(), file: "parts.bin".into(), parts: 30 }).unwrap()
}

#[test]
fn check_and_download() {
    let fixture = Catalog::from_json(JSON).unwrap();
    let base = serve(manifest_json(&fixture.generated));
    let manifest = check(&base, T).unwrap();
    assert_eq!(manifest.generated, fixture.generated);
    assert_eq!(download(&base, &manifest, T).unwrap(), fixture);
}

#[test]
fn mismatched_generated() {
    let base = serve(manifest_json("2099-01-01T00:00:00Z"));
    let manifest = check(&base, T).unwrap();
    assert_eq!(download(&base, &manifest, T), Err(UpdateError::Mismatch));
}

#[test]
fn closed_port_is_http_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    assert!(matches!(check(&base, T), Err(UpdateError::Http(_))));
}

#[test]
fn bad_manifest() {
    let base = serve("{".into());
    assert!(matches!(check(&base, T), Err(UpdateError::Manifest(_))));
}
