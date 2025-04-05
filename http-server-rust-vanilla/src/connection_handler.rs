use std::collections::HashMap;
use std::io::{ErrorKind, prelude::*};
use std::net::TcpStream;

use serde::{Deserialize, Serialize};
use serde_json::Result as JsonResult;

#[derive(Deserialize, Serialize, Debug)]
struct JsonBody {
    id: u32,
    value: String,
}

pub enum ConnectionStatus {
    Complete,
    WouldBlock,
    Error,
}

pub enum ConnectionState {
    Read {
        buffer: Vec<u8>,
        bytes_read: usize,
    },
    Write {
        response: Vec<u8>,
        bytes_written: usize,
    },
    Flush,
}

pub fn handle_connection(mut stream: &TcpStream) -> ConnectionStatus {
    let mut buff = [0u8; 4096];
    let bytes_read = match stream.read(&mut buff) {
        Ok(n) => n,
        Err(e) => {
            if e.kind() == ErrorKind::WouldBlock {
                return ConnectionStatus::WouldBlock;
            } else {
                eprintln!("Failed to read: {}", e);
                return ConnectionStatus::Error;
            }
        }
    };

    if bytes_read == 0 {
        return ConnectionStatus::Complete;
    }

    let request_str = match std::str::from_utf8(&buff[0..bytes_read]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Invalid UTF-8 sequence: {}", e);
            return ConnectionStatus::Error;
        }
    };

    // Parse headers and get content length
    let mut lines = request_str.lines();
    let request_line = match lines.next() {
        Some(line) => line,
        None => {
            eprintln!("Empty request");
            return ConnectionStatus::Complete;
        }
    };

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        eprintln!("Invalid request line: {}", request_line);
        stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").ok();
        return ConnectionStatus::Complete;
    }

    let method = parts[0];
    let path = parts[1];

    let mut headers = HashMap::new();
    let mut content_length = 0;

    for line in lines {
        if line.is_empty() {
            break;
        }

        if let Some((key, value)) = line.split_once(':') {
            let key_lower = key.trim().to_lowercase();
            let value = value.trim().to_string();

            // Parse Content-Length specifically
            if key_lower == "content-length" {
                if let Ok(len) = value.parse::<usize>() {
                    content_length = len;
                }
            }

            headers.insert(key_lower, value);
        }
    }

    // Find body start
    let mut body = "";
    if let Some(body_index) = request_str.find("\r\n\r\n") {
        body = &request_str[body_index + 4..];

        // Validate body size against Content-Length
        if content_length > 0 && body.len() < content_length {
            // Body is incomplete - ideally we would read more data here
            eprintln!(
                "Incomplete body: received {} bytes but Content-Length is {}",
                body.len(),
                content_length
            );
            stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n").ok();
            return ConnectionStatus::Complete;
        }
    }

    // Process request
    let mut response = String::from("HTTP/1.1 404 Not Found\r\n\r\n");

    if method == "GET" && path.starts_with("/echo/") {
        if path.len() > 6 {
            let content = &path[6..];
            response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                content.len(),
                content
            );
        }
    } else if method == "POST" && path == "/json" {
        let content_type = headers
            .get("content-type")
            .cloned()
            .unwrap_or_else(|| "application/json".to_string());

        if content_type.contains("application/json") && !body.is_empty() {
            let json_result: JsonResult<JsonBody> = serde_json::from_str(body);

            match json_result {
                Ok(mut json_body) => {
                    json_body.id += 1;
                    if let Ok(modified_body) = serde_json::to_string(&json_body) {
                        response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                            modified_body.len(),
                            modified_body
                        );
                    } else {
                        response = "HTTP/1.1 500 Internal Server Error\r\n\r\n".to_string();
                    }
                }
                Err(e) => {
                    eprintln!("Failed to parse JSON body: {}", e);
                    response = "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
                }
            }
        } else {
            response = "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
        }
    } else if method == "GET" && path == "/" {
        response = "HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\nHello world!".to_string();
    }

    match stream.write_all(response.as_bytes()) {
        Ok(_) => {
            if let Err(e) = stream.flush() {
                if e.kind() == ErrorKind::WouldBlock {
                    return ConnectionStatus::WouldBlock;
                }
                eprintln!("Failed to flush response: {}", e);
                return ConnectionStatus::Error;
            } else {
                return ConnectionStatus::Complete;
            }
        }
        Err(e) => {
            if e.kind() == ErrorKind::WouldBlock {
                return ConnectionStatus::WouldBlock;
            }
            eprintln!("Failed to write response: {}", e);
            return ConnectionStatus::Error;
        }
    }
}

// Helper function to find the end of an HTTP request (double CRLF)
pub fn find_request_end(buffer: &[u8]) -> Option<usize> {
    // First, find the end of headers
    let mut header_end = None;
    for i in 3..buffer.len() {
        if buffer[i - 3] == b'\r'
            && buffer[i - 2] == b'\n'
            && buffer[i - 1] == b'\r'
            && buffer[i] == b'\n'
        {
            header_end = Some(i);
            break;
        }
    }

    // If headers aren't complete, can't process further
    let header_end = header_end?;

    // Parse headers to find Content-Length
    let headers = std::str::from_utf8(&buffer[0..header_end]).ok()?;

    // Default to 0 if no Content-Length or not a POST/PUT request
    let mut content_length = 0;

    // Check if this is a POST/PUT request by looking at the first line
    let first_line = headers.lines().next()?;
    let method = first_line.split_whitespace().next()?;

    if method == "POST" || method == "PUT" {
        // Look for Content-Length header
        for line in headers.lines() {
            if line.to_lowercase().starts_with("content-length:") {
                if let Some(length_str) = line.split(':').nth(1) {
                    if let Ok(length) = length_str.trim().parse::<usize>() {
                        content_length = length;
                        break;
                    }
                }
            }
        }
    }

    // Check if we have the full body
    let body_start = header_end + 1;
    let expected_end = body_start + content_length;

    if buffer.len() >= expected_end {
        Some(expected_end - 1) // Return index of last byte
    } else {
        None // Need more data
    }
}

// Process HTTP request and generate response
pub fn process_http_request(request_str: &str) -> String {
    // Parse headers and get content length
    let mut lines = request_str.lines();
    let request_line = match lines.next() {
        Some(line) => line,
        None => return "HTTP/1.1 400 Bad Request\r\n\r\n".to_string(),
    };

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
    }

    let method = parts[0];
    let path = parts[1];

    let mut headers = HashMap::new();
    let mut content_length = 0;

    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }

        if let Some((key, value)) = line.split_once(':') {
            let key_lower = key.trim().to_lowercase();
            let value = value.trim().to_string();

            if key_lower == "content-length" {
                if let Ok(len) = value.parse::<usize>() {
                    content_length = len;
                }
            }

            headers.insert(key_lower, value);
        }
    }

    // Find body
    let mut body = "";
    if let Some(body_index) = request_str.find("\r\n\r\n") {
        body = &request_str[body_index + 4..];
    }

    // Process request
    let mut response = String::from("HTTP/1.1 404 Not Found\r\n\r\n");

    if method == "GET" && path.starts_with("/echo/") {
        if path.len() > 6 {
            let content = &path[6..];
            response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                content.len(),
                content
            );
        }
    } else if method == "POST" && path == "/json" {
        let content_type = headers
            .get("content-type")
            .cloned()
            .unwrap_or_else(|| "application/json".to_string());

        if content_type.contains("application/json") && !body.is_empty() {
            let json_result: JsonResult<JsonBody> = serde_json::from_str(body);

            match json_result {
                Ok(mut json_body) => {
                    json_body.id += 1;
                    if let Ok(modified_body) = serde_json::to_string(&json_body) {
                        response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                            modified_body.len(),
                            modified_body
                        );
                    } else {
                        response = "HTTP/1.1 500 Internal Server Error\r\n\r\n".to_string();
                    }
                }
                Err(e) => {
                    eprintln!("Failed to parse JSON body: {}", e);
                    response = "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
                }
            }
        } else {
            response = "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
        }
    } else if method == "GET" && path == "/" {
        response = "HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\nHello world!".to_string();
    }

    response
}
