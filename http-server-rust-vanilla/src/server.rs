use crate::connection_handler::{
    ConnectionState, find_request_end, handle_connection, process_http_request,
};
use crate::thread_pool::ThreadPool;
use libc::{
    EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLLIN, EPOLLOUT, close, epoll_create1, epoll_ctl, epoll_event,
    epoll_wait,
};
use std::io::{ErrorKind, Read, Write};
use std::{
    collections::HashMap,
    io,
    net::{TcpListener, TcpStream},
    os::fd::{AsRawFd, RawFd},
    thread,
};

pub fn use_threads(listener: TcpListener) {
    for stream in listener.incoming() {
        let stream = stream.unwrap();

        thread::spawn(move || {
            handle_connection(&stream);
        });
    }
}

pub fn use_thread_pool(listener: TcpListener, thread_pool_size: usize) {
    let pool = ThreadPool::new(thread_pool_size);
    for stream in listener.incoming() {
        let stream = stream.unwrap();

        pool.execute(move || {
            handle_connection(&stream);
        });
    }
}

const MAX_EVENTS: usize = 1024;
pub fn use_epoll(listener: TcpListener) -> io::Result<()> {
    unsafe {
        let epoll_fd = epoll_create1(0);
        if epoll_fd == -1 {
            return Err(io::Error::last_os_error());
        }

        let listener_fd = listener.as_raw_fd();

        let mut event = epoll_event {
            events: EPOLLIN as u32,
            u64: listener_fd as u64,
        };

        if epoll_ctl(epoll_fd, EPOLL_CTL_ADD, listener_fd, &mut event) == -1 {
            return Err(io::Error::last_os_error());
        }

        let mut events = vec![epoll_event { events: 0, u64: 0 }; MAX_EVENTS];
        let mut connections: HashMap<RawFd, (TcpStream, ConnectionState)> = HashMap::new();

        'event_loop: loop {
            let n = epoll_wait(epoll_fd, events.as_mut_ptr(), MAX_EVENTS as i32, -1);
            let mut completed_fds = Vec::new();
            if n == -1 {
                println!("Failed to wait on fd set");
                close(epoll_fd);
                return Err(io::Error::last_os_error());
            }

            for i in 0..n as usize {
                let fd = events[i].u64 as i32;

                if fd == listener_fd {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let conn_fd = stream.as_raw_fd();
                            stream.set_nonblocking(true)?;

                            let mut event = epoll_event {
                                events: EPOLLIN as u32 | EPOLLOUT as u32,
                                u64: conn_fd as u64,
                            };

                            if epoll_ctl(epoll_fd, EPOLL_CTL_ADD, conn_fd, &mut event) == -1 {
                                println!("Failed to add client socket to epoll");
                                libc::close(conn_fd);
                                continue;
                            }

                            connections.insert(
                                conn_fd,
                                (
                                    stream,
                                    ConnectionState::Read {
                                        buffer: Vec::with_capacity(4096),
                                        bytes_read: 0,
                                    },
                                ),
                            );
                        }
                        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                            continue;
                        }
                        Err(e) => {
                            println!("Failed to accept connection: {}", e);
                            break 'event_loop;
                        }
                    }
                } else {
                    // Handle existing connections
                    let (stream, state) = match connections.get_mut(&fd) {
                        Some(conn) => conn,
                        None => continue, // Connection not found, skip
                    };

                    match state {
                        ConnectionState::Read { buffer, bytes_read } => {
                            // Check if we can read
                            if event.u64 == EPOLLIN as u64 {
                                let mut temp_buffer = [0u8; 4096];
                                match stream.read(&mut temp_buffer) {
                                    Ok(0) => {
                                        // Connection closed by client
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                    Ok(n) => {
                                        // Append to buffer
                                        buffer.extend_from_slice(&temp_buffer[0..n]);
                                        *bytes_read += n;

                                        // Check if we have a complete HTTP request
                                        if let Some(idx) = find_request_end(buffer) {
                                            // Process request
                                            let request =
                                                String::from_utf8_lossy(&buffer[0..idx + 4])
                                                    .to_string();
                                            let response = process_http_request(&request);

                                            println!(
                                                "Got full request: {}",
                                                request.lines().next().unwrap_or("")
                                            );

                                            // Transition to Write state
                                            *state = ConnectionState::Write {
                                                response: response.into_bytes(),
                                                bytes_written: 0,
                                            };
                                        }
                                    }
                                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                        // Not ready to read
                                    }
                                    Err(e) => {
                                        eprintln!("Error reading from socket: {}", e);
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                }
                            }
                        }

                        ConnectionState::Write {
                            response,
                            bytes_written,
                        } => {
                            // Check if we can write
                            if event.u64 == EPOLLOUT as u64 {
                                match stream.write(&response[*bytes_written..]) {
                                    Ok(0) => {
                                        // Connection closed
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                    Ok(n) => {
                                        *bytes_written += n;

                                        // Check if response is fully written
                                        if *bytes_written == response.len() {
                                            // Transition to Flush state
                                            *state = ConnectionState::Flush;
                                        }
                                    }
                                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                        // Not ready to write
                                    }
                                    Err(e) => {
                                        eprintln!("Error writing to socket: {}", e);
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                }
                            }
                        }

                        ConnectionState::Flush => {
                            // Try to flush the stream
                            if event.u64 == EPOLLOUT as u64 {
                                match stream.flush() {
                                    Ok(_) => {
                                        println!("Sent response");

                                        // Connection complete, reset to Read state for next request
                                        *state = ConnectionState::Read {
                                            buffer: Vec::with_capacity(4096),
                                            bytes_read: 0,
                                        };
                                    }
                                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                        // Not ready to flush
                                    }
                                    Err(e) => {
                                        eprintln!("Error flushing socket: {}", e);
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Clean up completed connections
            for fd in completed_fds {
                if let Some((_, _)) = connections.remove(&fd) {
                    let mut event = epoll_event { events: 0, u64: 0 };
                    if epoll_ctl(epoll_fd, EPOLL_CTL_DEL, fd, &mut event) == -1 {
                        eprintln!(
                            "Failed to remove fd {} from epoll: {}",
                            fd,
                            io::Error::last_os_error()
                        );
                    }
                    // No need to close fd explicitly, TcpStream's Drop will handle it
                }
            }

            // Print stats periodically
            println!("Requests in flight: {}", connections.len());
        }
        close(epoll_fd);
        Ok(())
    }
}
