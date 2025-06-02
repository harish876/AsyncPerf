use crate::connection_handler::{ConnectionState, find_request_end, process_http_request};
use libc::{EPOLLIN, EPOLLOUT, close, epoll_create1, epoll_event, epoll_wait};
use std::io::{Read, Write};
use std::os::fd::RawFd;
use std::{
    collections::HashMap,
    io,
    net::{TcpListener, TcpStream},
    os::fd::AsRawFd,
};

use log::{debug, error};
const MAX_EVENTS: usize = 1024;

fn would_block(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::WouldBlock
}

fn interrupted(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::Interrupted
}

fn is_readable(event: &epoll_event) -> bool {
    (event.events & EPOLLIN as u32) != 0
}

fn is_writable(event: &epoll_event) -> bool {
    (event.events & EPOLLOUT as u32) != 0
}

fn readable_event(key: u64) -> libc::epoll_event {
    libc::epoll_event {
        events: libc::EPOLLIN as u32 | libc::EPOLLET as u32,
        u64: key,
    }
}

fn writable_event(key: u64) -> libc::epoll_event {
    libc::epoll_event {
        events: libc::EPOLLOUT as u32 | libc::EPOLLET as u32,
        u64: key,
    }
}

#[allow(unused_macros)]
macro_rules! syscall {
    ($fn: ident ( $($arg: expr),* $(,)* ) ) => {{
        let res = unsafe { libc::$fn($($arg, )*) };
        if res == -1 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(res)
        }
    }};
}

fn add_interest(epoll_fd: RawFd, fd: RawFd, mut event: libc::epoll_event) -> io::Result<()> {
    syscall!(epoll_ctl(epoll_fd, libc::EPOLL_CTL_ADD, fd, &mut event))?;
    Ok(())
}

fn modify_interest(epoll_fd: RawFd, fd: RawFd, mut event: libc::epoll_event) -> io::Result<()> {
    syscall!(epoll_ctl(epoll_fd, libc::EPOLL_CTL_MOD, fd, &mut event))?;
    Ok(())
}

fn remove_interest(epoll_fd: RawFd, fd: RawFd) -> io::Result<()> {
    syscall!(epoll_ctl(
        epoll_fd,
        libc::EPOLL_CTL_DEL,
        fd,
        std::ptr::null_mut()
    ))?;
    Ok(())
}

fn handle_connection_event(
    epoll_fd: RawFd,
    connection: &mut TcpStream,
    state: &mut ConnectionState,
    event: &epoll_event,
) -> io::Result<bool> {
    match state {
        ConnectionState::Read { buffer, bytes_read } => {
            if !is_readable(event) {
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

                modify_interest(
                    epoll_fd,
                    connection.as_raw_fd(),
                    writable_event(connection.as_raw_fd() as u64),
                )?;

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
            if !is_writable(event) {
                return Ok(false);
            }

            match connection.write(&response[*bytes_written..]) {
                Ok(n) => {
                    *bytes_written += n;
                    debug!("Wrote {} bytes, total: {}", n, bytes_written);

                    if *bytes_written == response.len() {
                        debug!("Full response written");
                        modify_interest(
                            epoll_fd,
                            connection.as_raw_fd(),
                            readable_event(connection.as_raw_fd() as u64),
                        )?;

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
                    return handle_connection_event(epoll_fd, connection, state, event);
                }
                Err(err) => return Err(err),
            }
        }
    }
    Ok(false)
}

pub fn use_epoll(listener: TcpListener) -> io::Result<()> {
    unsafe {
        let epoll_fd = epoll_create1(0);
        if epoll_fd == -1 {
            return Err(io::Error::last_os_error());
        }

        listener.set_nonblocking(true)?;

        let event = readable_event(listener.as_raw_fd() as u64);
        add_interest(epoll_fd, listener.as_raw_fd(), event)?;

        let mut events = vec![epoll_event { events: 0, u64: 0 }; MAX_EVENTS];
        let mut connections: HashMap<RawFd, (TcpStream, ConnectionState)> = HashMap::new();

        loop {
            let n = epoll_wait(epoll_fd, events.as_mut_ptr(), MAX_EVENTS as i32, -1);
            if n == -1 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                error!("Failed to wait on fd set: {:?}", io::Error::last_os_error());
                break;
            }

            for i in 0..n as usize {
                let fd = events[i].u64 as i32;

                match fd {
                    fd if fd == listener.as_raw_fd() => loop {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                stream.set_nonblocking(true)?;
                                let conn_fd = stream.as_raw_fd();

                                add_interest(epoll_fd, conn_fd, readable_event(conn_fd as u64))?;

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
                                break;
                            }
                            Err(e) => {
                                error!("Failed to accept connection: {}", e);
                                break;
                            }
                        }
                    },
                    token => {
                        let done = if let Some((connection, state)) = connections.get_mut(&token) {
                            handle_connection_event(epoll_fd, connection, state, &events[i])?
                        } else {
                            false
                        };

                        if done {
                            if let Some((mut _connection, _)) = connections.remove(&token) {
                                remove_interest(epoll_fd, token)?;
                            }
                        }
                    }
                }
            }
        }
        close(epoll_fd);
        Ok(())
    }
}
