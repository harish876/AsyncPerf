use hyper::header::CONTENT_TYPE;
use hyper::server::conn::Http;
use hyper::service::service_fn;
use hyper::{Body, Method, Request, Response, StatusCode};
use std::convert::Infallible;
use std::net::SocketAddr;
use tokio::net::TcpListener;
mod json;

async fn handle_request(req: Request<Body>) -> Result<Response<Body>, Infallible> {
    let path = req.uri().path().to_string();
    let method = req.method().clone();

    if method == Method::GET && path.starts_with("/echo/") {
        let name = path.trim_start_matches("/echo/").to_string();
        let json_response = serde_json::json!({ "message": name });
        let json_response_str = serde_json::to_string(&json_response).unwrap();
        let mut response = Response::new(Body::from(json_response_str));
        response
            .headers_mut()
            .insert(CONTENT_TYPE, "application/json".parse().unwrap());
        Ok(response)
    } else if method == Method::POST && path == "/json" {
        let whole_body = hyper::body::to_bytes(req.into_body()).await.unwrap();
        let body_str = String::from_utf8_lossy(&whole_body);
        
        let id_str = json::json_get(&body_str, "id");
        let value_str = json::json_get(&body_str, "value");

        match (id_str, value_str) {
            (Some(id_str), Some(value_str)) => {
                if let Ok(old_id) = id_str.parse::<u32>() {
                    let new_id = old_id + 1;
                    
                    let modified_body = format!(r#"{{"id":{},"value":"{}"}}"#, new_id, value_str);
                    
                    let mut response = Response::new(Body::from(modified_body));
                    response
                        .headers_mut()
                        .insert(CONTENT_TYPE, "application/json".parse().unwrap());
                    Ok(response)
                } else {
                    let mut response = Response::new(Body::from("Invalid JSON - failed to parse id"));
                    *response.status_mut() = StatusCode::BAD_REQUEST;
                    response
                        .headers_mut()
                        .insert(CONTENT_TYPE, "application/json".parse().unwrap());
                    Ok(response)
                }
            }
            _ => {
                let mut response = Response::new(Body::from("Invalid JSON - missing required fields"));
                *response.status_mut() = StatusCode::BAD_REQUEST;
                response
                    .headers_mut()
                    .insert(CONTENT_TYPE, "application/json".parse().unwrap());
                Ok(response)
            }
        }
    } else {
        Ok(Response::new(Body::from("Hello, World!")))
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let addr = SocketAddr::from(([0, 0, 0, 0], 4221));

    let listener = TcpListener::bind(addr).await?;
    println!("Listening on http://{}", addr);
    loop {
        let (tcp, _) = listener.accept().await?;
        let io = tcp;

        tokio::task::spawn(async move {
            if let Err(err) = Http::new()
                .serve_connection(io, service_fn(handle_request))
                .await
            {
                println!("Error serving connection: {:?}", err);
            }
        });
    }
}
