// SPDX-License-Identifier: AGPL-3.0-only
//! The fake blob server and blob mirror: one store of files in `blobs/`, uploads as Threema's
//! multipart form, downloads by id, `done` taken and nothing deleted.
//!
//! Blob server: `POST /upload`, `GET /{id}`, `POST /{id}/done`. Mirror: the same under
//! `/{device group id prefix}/`.

use std::{fs, path::PathBuf};

use data_encoding::HEXLOWER;

use crate::http::{Request, Response};

pub struct Blobs {
    dir: PathBuf,
}

/// The file in a multipart body: what lies between the part's headers and the closing boundary.
fn multipart_file(body: &[u8]) -> Option<&[u8]> {
    let line_end = body.windows(2).position(|pair| pair == b"\r\n")?;
    let boundary = &body[..line_end];
    let headers_end = body.windows(4).position(|four| four == b"\r\n\r\n")? + 4;
    let rest = &body[headers_end..];
    let mut closing = b"\r\n".to_vec();
    closing.extend_from_slice(boundary);
    let end = rest
        .windows(closing.len())
        .rposition(|window| window == closing)?;
    Some(&rest[..end])
}

impl Blobs {
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn file(&self, hex: &str) -> Option<PathBuf> {
        let valid = hex.len() == 32 && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
        valid.then(|| self.dir.join(hex.to_ascii_lowercase()))
    }

    pub fn handle(&self, request: &Request, mirror: bool) -> Response {
        let mut segments: Vec<&str> = request
            .path()
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        if mirror && !segments.is_empty() {
            // The device group's prefix: one store for all.
            segments.remove(0);
        }
        match (request.method.as_str(), segments.as_slice()) {
            ("POST", ["upload"]) => {
                let Some(data) = multipart_file(&request.body) else {
                    return Response::status(400);
                };
                let id = HEXLOWER.encode(&rand::random::<[u8; 16]>());
                match self.file(&id).map(|file| fs::write(file, data)) {
                    Some(Ok(())) => {
                        println!("blobs: stored {} bytes", data.len());
                        Response::text(id)
                    }
                    _ => Response::status(500),
                }
            }
            ("GET", [id]) => match self.file(id).and_then(|file| fs::read(file).ok()) {
                Some(data) => Response::bytes(data),
                None => Response::status(404),
            },
            ("POST", [id, "done"]) => match self.file(id) {
                Some(_) => Response::status(204),
                None => Response::status(404),
            },
            _ => Response::status(404),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: &str, target: &str, body: Vec<u8>) -> Request {
        Request {
            method: method.into(),
            target: target.into(),
            headers: Vec::new(),
            body,
        }
    }

    #[test]
    fn an_upload_comes_back_by_its_id() {
        let dir = std::env::temp_dir().join(format!("fake-blobs-{}", rand::random::<u64>()));
        let blobs = Blobs::new(dir.clone()).unwrap();
        let boundary = "---------------------------Boundary_Line";
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"blob\"; filename=\"blob.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(b"\x00\x01\r\n\x02");
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let id = String::from_utf8(
            blobs
                .handle(
                    &request("POST", "/4d/upload?deviceId=1&scope=local", body),
                    true,
                )
                .body,
        )
        .unwrap();
        let got = blobs.handle(&request("GET", &format!("/{id}"), Vec::new()), false);
        assert_eq!(got.body, b"\x00\x01\r\n\x02");
        assert_eq!(
            blobs
                .handle(&request("POST", &format!("/{id}/done"), Vec::new()), false)
                .status,
            204
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
