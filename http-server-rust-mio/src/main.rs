mod connection_handler;
mod server;

use env_logger::Builder;
use env_logger::Env;
use std::net::SocketAddr;

fn main() -> std::io::Result<()> {
    // Initialize logging
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();

    // Bind to all interfaces on port 4221
    let addr: SocketAddr = "0.0.0.0:4221".parse().unwrap();

    log::info!("Starting MIO-based HTTP server on {}", addr);
    server::use_mio(addr)
}
