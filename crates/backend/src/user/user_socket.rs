use std::time::Duration;

use serde::Deserialize;
use tokio::{
	io::{AsyncReadExt, AsyncWriteExt},
	net::{TcpListener, TcpStream},
	time::{sleep, timeout},
};

use super::{auth, shared_mod_files};
use crate::result::{ContextResult, Error, LogErrExt, Result};

const USER_SOCKET_BIND_ADDRESS: &str = "127.0.0.1";
const USER_SOCKET_POLL_INTERVAL: Duration = Duration::from_millis(100);

// Important: ports and phrase must be reflected in Everyone Client, or any other mods that rely on this.
const USER_SOCKET_PORT_RANGE_START: u16 = 43950;
const USER_SOCKET_PORT_RANGE_END: u16 = 43960;
const USER_SOCKET_PHRASE: &str = "RAI PAL";

const REQUEST_BUFFER_SIZE: usize = 16 * 1024;
const MAX_SHARED_FILE_SIZE: usize = 1024 * 1024;
const MAX_REQUEST_SIZE: usize = MAX_SHARED_FILE_SIZE + 64 * 1024;

// Don't let a client that connects but never sends a request hold a task open
// forever. The request line is sent immediately, so this only needs to cover
// slow local clients.
const REQUEST_READ_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SharedFileQuery {
	mod_id: String,
	file_name: String,
}

pub async fn start_user_socket_manager() {
	let mut bind_error_logged = false;

	loop {
		match bind_first_available_port().await {
			Ok((listener, port)) => {
				log::info!("User socket server is listening at {USER_SOCKET_BIND_ADDRESS}:{port}");
				bind_error_logged = false;

				// Accept connections without blocking OS threads, and handle each
				// one in its own task so a slow request can't stall the listener.
				loop {
					match listener.accept().await {
						Ok((stream, _)) => {
							tokio::spawn(async move {
								if let Err(error) = handle_socket_connection(stream).await {
									log::error!("Failed to handle user socket request: {error}");
								}
							});
						}
						Err(error) => {
							log::error!("User socket accept failed: {error}");
							break; // Break the inner loop to re-bind the listener
						}
					}
				}
			}
			Err(error) => {
				if !bind_error_logged {
					log::error!("Failed to start user socket server: {error}");
					bind_error_logged = true;
				}
			}
		}

		// If binding fails or the accept loop breaks, sleep briefly before retrying
		sleep(USER_SOCKET_POLL_INTERVAL).await;
	}
}

fn header_end(data: &[u8]) -> Option<usize> {
	data.windows(4).position(|window| window == b"\r\n\r\n")
}

fn content_length(headers: &str) -> usize {
	headers
		.lines()
		.find_map(|line| {
			let (name, value) = line.split_once(':')?;
			if !name.eq_ignore_ascii_case("content-length") {
				return None;
			}
			value
				.trim()
				.parse()
				.ok_or_log("Invalid Content-Length header")
		})
		.unwrap_or(0)
}

async fn read_request(stream: &mut TcpStream) -> Result<Vec<u8>> {
	let mut data = Vec::new();
	let mut buffer = vec![0_u8; REQUEST_BUFFER_SIZE];

	loop {
		let Ok(read_result) = timeout(REQUEST_READ_TIMEOUT, stream.read(&mut buffer)).await else {
			log::debug!("Timed out waiting for user socket request");
			break;
		};
		let bytes_read = read_result.context("failed to read user socket request")?;

		if bytes_read == 0 {
			break;
		}

		data.extend_from_slice(&buffer[..bytes_read]);

		if let Some(end) = header_end(&data) {
			let headers = String::from_utf8_lossy(&data[..end]);
			let total_length = end + 4 + content_length(&headers);
			if data.len() >= total_length {
				data.truncate(total_length);
				break;
			}
		}

		if data.len() >= MAX_REQUEST_SIZE {
			break;
		}
	}

	Ok(data)
}

async fn handle_socket_connection(mut stream: TcpStream) -> Result {
	let request = read_request(&mut stream).await?;
	let Some(end) = header_end(&request) else {
		write_http_response(&mut stream, 400, "Bad Request", "Malformed request").await?;
		return Ok(());
	};

	let headers = String::from_utf8_lossy(&request[..end]);
	let body = &request[end + 4..];
	let Some(request_line) = headers.lines().next() else {
		write_http_response(&mut stream, 400, "Bad Request", "Malformed request").await?;
		return Ok(());
	};

	let mut line_parts = request_line.split_whitespace();
	let method = line_parts.next().unwrap_or_default();
	let target = line_parts.next().unwrap_or_default();
	let (path, query) = target.split_once('?').unwrap_or((target, ""));

	match (method, path) {
		("GET", "/check") => {
			write_http_response(&mut stream, 200, "OK", USER_SOCKET_PHRASE).await?;
		}
		("GET", "/token") => handle_token(&mut stream).await?,
		("GET", "/shared-file") => handle_shared_file_read(&mut stream, query).await?,
		("PUT", "/shared-file") => handle_shared_file_write(&mut stream, query, body).await?,
		(_, "/shared-file") => {
			write_http_response(
				&mut stream,
				405,
				"Method Not Allowed",
				"Only GET and PUT are supported for shared files",
			)
			.await?;
		}
		_ => {
			write_http_response(&mut stream, 404, "Not Found", "Unknown path").await?;
		}
	}

	Ok(())
}

async fn handle_token(stream: &mut TcpStream) -> Result {
	match auth::read_auth_token() {
		Ok(access_token) => {
			write_http_response(stream, 200, "OK", &access_token).await?;
		}
		Err(error) => {
			write_http_response(
				stream,
				401,
				"Unauthorized",
				"User is not authenticated in Rai Pal",
			)
			.await?;
			log::debug!("Unable to serve /token because token is unavailable: {error}");
		}
	}

	Ok(())
}

fn parse_shared_file_query(query: &str) -> Result<SharedFileQuery> {
	serde_urlencoded::from_str(query)
		.map_err(|error| Error::SharedModFile(format!("Invalid shared file query: {error}")))
}

async fn handle_shared_file_read(stream: &mut TcpStream, query: &str) -> Result {
	let Ok(query) = parse_shared_file_query(query) else {
		write_http_response(stream, 400, "Bad Request", "Invalid shared file query").await?;
		return Ok(());
	};

	match shared_mod_files::read(&query.mod_id, &query.file_name) {
		Ok(contents) => {
			write_http_response(stream, 200, "OK", &contents).await?;
		}
		Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
			write_http_response(stream, 404, "Not Found", "File does not exist").await?;
		}
		Err(error) => {
			log::warn!("Failed to read shared mod file: {error}");
			write_http_response(stream, 400, "Bad Request", "Unable to read file").await?;
		}
	}

	Ok(())
}

async fn handle_shared_file_write(stream: &mut TcpStream, query: &str, body: &[u8]) -> Result {
	let Ok(query) = parse_shared_file_query(query) else {
		write_http_response(stream, 400, "Bad Request", "Invalid shared file query").await?;
		return Ok(());
	};

	if body.len() > MAX_SHARED_FILE_SIZE {
		write_http_response(stream, 413, "Payload Too Large", "File is too large").await?;
		return Ok(());
	}

	let Ok(contents) = std::str::from_utf8(body) else {
		write_http_response(stream, 400, "Bad Request", "File contents must be UTF-8").await?;
		return Ok(());
	};

	match shared_mod_files::write(&query.mod_id, &query.file_name, contents) {
		Ok(()) => {
			write_http_response(stream, 200, "OK", "").await?;
		}
		Err(error) => {
			log::warn!("Failed to write shared mod file: {error}");
			write_http_response(stream, 400, "Bad Request", "Unable to write file").await?;
		}
	}

	Ok(())
}

async fn write_http_response(
	stream: &mut TcpStream,
	status_code: u16,
	status_text: &str,
	body: &str,
) -> Result {
	let response = format!(
		"HTTP/1.1 {status_code} {status_text}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
		body.len(),
		body
	);

	stream
		.write_all(response.as_bytes())
		.await
		.context("failed to write user socket response")?;
	stream
		.flush()
		.await
		.context("failed to flush user socket response")?;

	Ok(())
}

async fn bind_first_available_port() -> Result<(TcpListener, u16)> {
	for port in USER_SOCKET_PORT_RANGE_START..=USER_SOCKET_PORT_RANGE_END {
		match TcpListener::bind((USER_SOCKET_BIND_ADDRESS, port)).await {
			Ok(listener) => return Ok((listener, port)),
			Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {}
			Err(error) => {
				return Err(Error::Auth(format!(
					"Failed to bind user socket at {USER_SOCKET_BIND_ADDRESS}:{port}: {error}"
				)));
			}
		}
	}

	Err(Error::Auth(format!(
		"No available user socket ports in range {USER_SOCKET_PORT_RANGE_START}..={USER_SOCKET_PORT_RANGE_END}"
	)))
}
