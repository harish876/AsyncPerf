use crate::connection_handler::{find_request_end, process_http_request};
use log::{debug, error};
use mio::net::{TcpListener, TcpStream};
use mio::{Events, Interest, Poll, Token};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::SocketAddr;

const SERVER: Token = Token(0);
const CLIENT_START: Token = Token(1);

#[derive(Debug)]
enum ConnectionState {
    Read {
        buffer: Vec<u8>,
        bytes_read: usize,
    },
    Write {
        response: Vec<u8>,
        bytes_written: usize,
    },
}

fn would_block(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::WouldBlock
}

fn interrupted(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::Interrupted
}

fn handle_connection_event(
    registry: &mio::Registry,
    connection: &mut TcpStream,
    state: &mut ConnectionState,
    event: &mio::event::Event,
) -> io::Result<bool> {
    match state {
        ConnectionState::Read { buffer, bytes_read } => {
            if !event.is_readable() {
                return Ok(false);
            }

            let mut connection_closed = false;
            let mut done_reading = false;

            loop {
                let mut temp_buffer = [0u8; 4096];
                match connection.read(&mut temp_buffer) {
                    Ok(0) => {
                        connection_closed = true;
                        break;
                    }
                    Ok(n) => {
                        buffer.extend_from_slice(&temp_buffer[0..n]);
                        *bytes_read += n;

                        if let Some(_idx) = find_request_end(buffer) {
                            done_reading = true;
                            break;
                        }
                    }
                    Err(ref err) if would_block(err) => break,
                    Err(ref err) if interrupted(err) => continue,
                    Err(err) => return Err(err),
                }
            }

            if connection_closed {
                debug!("Connection closed");
                return Ok(true);
            }

            if done_reading {
                let request = String::from_utf8_lossy(&buffer[0..*bytes_read]).to_string();
                debug!("Received request: {}", request.lines().next().unwrap_or(""));

                let response = process_http_request(&request);
                debug!("Generated response: {}", response);

                registry.reregister(connection, event.token(), Interest::WRITABLE)?;

                *state = ConnectionState::Write {
                    response: response.into_bytes(),
                    bytes_written: 0,
                };
            }
        }
        ConnectionState::Write {
            response,
            bytes_written,
        } => {
            if !event.is_writable() {
                return Ok(false);
            }

            match connection.write(&response[*bytes_written..]) {
                Ok(n) => {
                    *bytes_written += n;
                    debug!("Wrote {} bytes, total: {}", n, bytes_written);

                    if *bytes_written == response.len() {
                        debug!("Full response written");
                        registry.reregister(connection, event.token(), Interest::READABLE)?;
                        *state = ConnectionState::Read {
                            buffer: Vec::with_capacity(4096),
                            bytes_read: 0,
                        };
                    }
                }
                Err(ref err) if would_block(err) => {
                    debug!("Write would block");
                }
                Err(ref err) if interrupted(err) => {
                    return handle_connection_event(registry, connection, state, event)
                }
                Err(err) => return Err(err),
            }
        }
    }
    Ok(false)
}

pub fn use_mio(addr: SocketAddr) -> io::Result<()> {
    let mut poll = Poll::new()?;
    let mut events = Events::with_capacity(1024);

    let mut listener = TcpListener::bind(addr)?;
    poll.registry()
        .register(&mut listener, SERVER, Interest::READABLE)?;

    let mut connections: HashMap<Token, (TcpStream, ConnectionState)> = HashMap::new();
    let mut next_token = CLIENT_START.0;

    loop {
        if let Err(err) = poll.poll(&mut events, None) {
            if interrupted(&err) {
                continue;
            }
            return Err(err);
        }

        for event in events.iter() {
            match event.token() {
                SERVER => loop {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let token = Token(next_token);
                            next_token += 1;

                            poll.registry()
                                .register(&mut stream, token, Interest::READABLE)?;

                            connections.insert(
                                token,
                                (
                                    stream,
                                    ConnectionState::Read {
                                        buffer: Vec::with_capacity(4096),
                                        bytes_read: 0,
                                    },
                                ),
                            );
                        }
                        Err(ref e) if would_block(e) => {
                            break;
                        }
                        Err(e) => {
                            error!("Failed to accept connection: {}", e);
                            return Err(e);
                        }
                    }
                },
                token => {
                    let done = if let Some((connection, state)) = connections.get_mut(&token) {
                        handle_connection_event(poll.registry(), connection, state, event)?
                    } else {
                        false
                    };
                    if done {
                        if let Some((mut connection, _)) = connections.remove(&token) {
                            poll.registry().deregister(&mut connection)?;
                        }
                    }
                }
            }
        }
    }
}
