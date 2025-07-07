use std::collections::HashMap;

use log::{debug, error};
use crate::json;

pub enum ConnectionStatus {
    Complete,
    WouldBlock,
    Error,
}

#[derive(Clone)]
pub enum ConnectionState {
    Read {
        buffer: Vec<u8>,
        bytes_read: usize,
    },
    Write {
        response: Vec<u8>,
        bytes_written: usize,
    },
}

// Helper function to find the end of an HTTP request (double CRLF)
pub fn find_request_end(buffer: &[u8]) -> Option<usize> {
    for i in 3..buffer.len() {
        if buffer[i - 3] == b'\r'
            && buffer[i - 2] == b'\n'
            && buffer[i - 1] == b'\r'
            && buffer[i] == b'\n'
        {
            return Some(i);
        }
    }
    None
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

    let mut body = "";
    if let Some(body_index) = request_str.find("\r\n\r\n") {
        body = &request_str[body_index + 4..];
        debug!("Body in request: {:?}", body);
    }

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
            let id_str = json::json_get(body, "id");
            let value_str = json::json_get(body, "value");

            match (id_str, value_str) {
                (Some(id_str), Some(value_str)) => {
                    if let Ok(old_id) = id_str.parse::<u32>() {
                        let new_id = old_id + 1;
                        
                        let modified_body = format!(r#"{{"id":{},"value":"{}"}}"#, new_id, value_str);
                        
                        response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                            modified_body.len(),
                            modified_body
                        );
                    } else {
                        error!("Failed to parse id as u32: {}", id_str);
                        response = "HTTP/1.1 400 Bad Request\r\n\r\n".to_string();
                    }
                }
                _ => {
                    error!("Failed to parse JSON body - missing required fields");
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
