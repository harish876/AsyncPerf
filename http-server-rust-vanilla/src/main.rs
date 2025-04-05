use env_logger::Builder;
use http_server_rust::server;
use log::{LevelFilter, info};
use std::net::TcpListener;

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("0.0.0.0:4221").unwrap();

    Builder::new().filter_level(LevelFilter::Info).init();

    info!("Running server with epoll - single threaded");
    listener.set_nonblocking(true)?;
    let _ = server::use_epoll(listener.try_clone().unwrap());
    Ok(())
}
