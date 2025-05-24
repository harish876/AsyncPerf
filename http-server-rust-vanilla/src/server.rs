use crate::connection_handler::{ConnectionState, find_request_end, process_http_request};
use libc::{
    EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLLIN, EPOLLOUT, close, epoll_create1, epoll_ctl, epoll_event,
    epoll_wait,
};
use std::io::{ErrorKind, Read, Write};
use std::{
    io,
    net::{TcpListener, TcpStream},
    os::fd::{AsRawFd},
};

use log::{debug, error};
const MAX_EVENTS: usize = 1024;
const FD_SETSIZE: usize = 1024;

pub fn use_epoll(listener: TcpListener) -> io::Result<()> {
    unsafe {
        let epoll_fd = epoll_create1(0);
        if epoll_fd == -1 {
            return Err(io::Error::last_os_error());
        }

        listener.set_nonblocking(true)?;

        let server_fd = listener.as_raw_fd();

        let mut event = epoll_event {
            events: EPOLLIN as u32,
            u64: server_fd as u64,
        };

        if epoll_ctl(epoll_fd, EPOLL_CTL_ADD, server_fd, &mut event) == -1 {
            return Err(io::Error::last_os_error());
        }

        let mut events = vec![epoll_event { events: 0, u64: 0 }; MAX_EVENTS];
        let mut connections: Vec<Option<(TcpStream, ConnectionState)>> = Vec::with_capacity(FD_SETSIZE);
        connections.resize_with(FD_SETSIZE, || None);

        'event_loop: loop {
            let n = epoll_wait(epoll_fd, events.as_mut_ptr(), MAX_EVENTS as i32, -1);
            let mut completed_fds = Vec::new();
            if n == -1 {
                // EINTR is a signal interruption, so we just continue
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                error!("Failed to wait on fd set: {:?}", io::Error::last_os_error());
                break;
            }

            for i in 0..n as usize {
                let fd = events[i].u64 as i32;

                if fd == server_fd {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            stream.set_nonblocking(true)?;
                            let conn_fd = stream.as_raw_fd();

                            let mut event = epoll_event {
                                events: EPOLLIN as u32 | EPOLLOUT as u32,
                                u64: conn_fd as u64,
                            };

                            if epoll_ctl(epoll_fd, EPOLL_CTL_ADD, conn_fd, &mut event) == -1 {
                                error!("Failed to add client socket to epoll");
                                libc::close(conn_fd);
                                continue;
                            }

                            // Check fd bounds before inserting
                            let fd_usize = conn_fd as usize;
                            if fd_usize >= FD_SETSIZE {
                                error!("File descriptor {} exceeds maximum size", conn_fd);
                                libc::close(conn_fd);
                                continue;
                            }

                            connections[fd_usize] = Some((
                                stream,
                                ConnectionState::Read {
                                    buffer: Vec::with_capacity(4096),
                                    bytes_read: 0,
                                },
                            ));
                        }
                        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                            continue;
                        }
                        Err(e) => {
                            error!("Failed to accept connection: {}", e);
                            break 'event_loop;
                        }
                    }
                } else {
                    let fd_usize = fd as usize;
                    if fd_usize >= FD_SETSIZE {
                        error!("Invalid file descriptor: {}", fd);
                        continue;
                    }

                    let (stream, state) = match &mut connections[fd_usize] {
                        Some(conn) => conn,
                        None => continue,
                    };

                    match state {
                        ConnectionState::Read { buffer, bytes_read } => {
                            if (event.events & (EPOLLIN as u32)) != 0 {
                                let mut temp_buffer = [0u8; 4096];
                                match stream.read(&mut temp_buffer) {
                                    Ok(0) => {
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                    Ok(n) => {
                                        buffer.extend_from_slice(&temp_buffer[0..n]);
                                        *bytes_read += n;

                                        if let Some(_idx) = find_request_end(buffer) {
                                            let request =
                                                String::from_utf8_lossy(&buffer[0..*bytes_read])
                                                    .to_string();

                                            debug!(
                                                "Got full request: {}",
                                                request.lines().next().unwrap_or("")
                                            );

                                            let response = process_http_request(&request);

                                            *state = ConnectionState::Write {
                                                response: response.into_bytes(),
                                                bytes_written: 0,
                                            };
                                        }
                                    }
                                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                        continue;
                                    }
                                    Err(e) => {
                                        error!("Error reading from socket: {}", e);
                                        completed_fds.push(fd);
                                        continue;
                                    }
                                }
                            }
                        }

                        ConnectionState::Write {
                            response,
                            bytes_written,
                        } => match stream.write(&response[*bytes_written..]) {
                            Ok(0) => {
                                completed_fds.push(fd);
                                continue;
                            }
                            Ok(n) => {
                                *bytes_written += n;
                                if *bytes_written == response.len() {
                                    *state = ConnectionState::Flush;
                                }
                            }
                            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                            Err(e) => {
                                error!("Error writing to socket: {}", e);
                                completed_fds.push(fd);
                                continue;
                            }
                        },

                        ConnectionState::Flush => match stream.flush() {
                            Ok(_) => {
                                *state = ConnectionState::Read {
                                    buffer: Vec::with_capacity(4096),
                                    bytes_read: 0,
                                };
                            }
                            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                            Err(e) => {
                                error!("Error flushing socket: {}", e);
                                completed_fds.push(fd);
                                continue;
                            }
                        },
                    }
                }
            }
            
            // Clean up completed connections
            for fd in completed_fds {
                let fd_usize = fd as usize;
                if fd_usize < FD_SETSIZE {
                    let mut event = epoll_event { events: 0, u64: 0 };
                    if epoll_ctl(epoll_fd, EPOLL_CTL_DEL, fd, &mut event) == -1 {
                        error!(
                            "Failed to remove fd {} from epoll: {}",
                            fd,
                            io::Error::last_os_error()
                        );
                    }
                    connections[fd_usize] = None;
                    // close(fd); //->Implicitly dropped 
                }
            }
        }
        close(epoll_fd);
        Ok(())
    }
}
