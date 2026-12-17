//! Development-only mock AI server for GreenRoom.
//! Listens on 127.0.0.1:8787 by default. Set MOCK_AI_PORT to change the port.
//! Endpoint: POST /v1/chat/completions (stream and non-stream).
//! Use API key "bad" or "invalid" to test the bad_key error path.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

fn main() {
    let port: u16 = std::env::var("MOCK_AI_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8787);
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("mock-ai: cannot bind 127.0.0.1:{port}: {err}");
            std::process::exit(1);
        }
    };
    println!("GreenRoom mock AI server: http://127.0.0.1:{port}/v1");
    println!("Use any API key. Use 'bad' or 'invalid' to get a 401 error.");
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                thread::spawn(move || {
                    if let Err(err) = handle(stream) {
                        eprintln!("mock-ai: request error: {err}");
                    }
                });
            }
            Err(err) => eprintln!("mock-ai: accept error: {err}"),
        }
    }
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let head = match read_request_head(&mut stream)? {
        Some(h) => h,
        None => return Ok(()),
    };
    let mut parts = head.lines();
    let request_line = parts.next().unwrap_or("");
    let mut rl = request_line.split_whitespace();
    let method = rl.next().unwrap_or("");
    let path = rl.next().unwrap_or("");
    let mut content_length = 0usize;
    let mut auth = String::new();
    for line in parts {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            if name == "content-length" {
                content_length = value.parse().unwrap_or(0);
            } else if name == "authorization" {
                auth = value.to_string();
            }
        }
    }
    let mut body = vec![0u8; content_length.min(2 * 1024 * 1024)];
    if !body.is_empty() {
        stream.read_exact(&mut body)?;
    }
    let body_text = String::from_utf8_lossy(&body).to_string();
    println!("mock-ai: {method} {path}");

    if method == "GET" && (path.ends_with("/models") || path == "/v1/models") {
        let payload = json!({
            "data": [
                { "id": "mock-coach", "object": "model" },
                { "id": "mock-fast", "object": "model" }
            ]
        });
        return send_json(&mut stream, 200, &payload.to_string());
    }

    if method != "POST" || !path.ends_with("/chat/completions") {
        let payload =
            json!({ "error": { "message": "Not found. Use POST /v1/chat/completions." } });
        return send_json(&mut stream, 404, &payload.to_string());
    }

    let lower_auth = auth.to_ascii_lowercase();
    if lower_auth.contains("bad") || lower_auth.contains("invalid") {
        let payload = json!({ "error": { "message": "Invalid API key (mock)." } });
        return send_json(&mut stream, 401, &payload.to_string());
    }

    let request: Value = serde_json::from_str(&body_text).unwrap_or(Value::Null);
    let model = request
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("mock-coach")
        .to_string();
    let stream_flag = request
        .get("stream")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let question = request
        .get("messages")
        .and_then(|v| v.as_array())
        .and_then(|list| {
            list.iter()
                .rev()
                .find(|m| m.get("role").and_then(|r| r.as_str()) == Some("user"))
        })
        .and_then(|m| m.get("content").and_then(|c| c.as_str()))
        .unwrap_or("")
        .trim()
        .to_string();

    if model.contains("missing") {
        let payload = json!({ "error": { "message": "Model not found (mock)." } });
        return send_json(&mut stream, 404, &payload.to_string());
    }

    let preview: String = question.chars().take(160).collect();
    let answer = format!(
        "Mock answer from GreenRoom's local test server.\n\nYou asked: \"{preview}\"\n\nThis reply streams word by word so you can test the Coach page without a real provider. Try Cancel while it is writing, or use a key that contains 'bad' to see the error card."
    );

    if !stream_flag {
        let payload = json!({
            "id": "mock-1",
            "model": model,
            "choices": [{
                "index": 0,
                "message": { "role": "assistant", "content": answer },
                "finish_reason": "stop"
            }]
        });
        return send_json(&mut stream, 200, &payload.to_string());
    }

    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n"
    )?;
    stream.flush()?;

    for word in answer.split_inclusive(' ') {
        let chunk = json!({
            "id": "mock-1",
            "model": model,
            "choices": [{ "index": 0, "delta": { "content": word }, "finish_reason": null }]
        });
        write!(stream, "data: {chunk}\n\n")?;
        stream.flush()?;
        thread::sleep(Duration::from_millis(35));
    }
    let end = json!({
        "id": "mock-1",
        "model": model,
        "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }]
    });
    write!(stream, "data: {end}\n\n")?;
    write!(stream, "data: [DONE]\n\n")?;
    stream.flush()?;
    Ok(())
}

fn read_request_head(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while !buf.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte)? {
            0 => {
                if buf.is_empty() {
                    return Ok(None);
                }
                break;
            }
            _ => buf.push(byte[0]),
        }
        if buf.len() > 64 * 1024 {
            break;
        }
    }
    Ok(Some(String::from_utf8_lossy(&buf).to_string()))
}

fn send_json(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}
