// SPDX-License-Identifier: AGPL-3.0-only
//! Fake Threema servers on the laptop (ADR 0043), for builds made for them (`FAKE_SERVERS=1
//! scripts/sdk-build.sh <arch>`) in the emulator and on the maintainer's test phone, so Threesea
//! and Threesea D can be tried together without Threema's servers.
//!
//! `threesea-fake-servers keys [DIR]` makes the keys a build needs; `threesea-fake-servers serve
//! [DIR]` runs every server: HTTPS and WebSockets on port 8443 (directory, blob server and
//! mirror, Safe, mediator, rendezvous; told apart by the host under `fake.threesea.test`) and the
//! chat server on port 5222. `scripts/fake-servers.sh` runs it. A tool for the laptop: it is in no
//! package.

#![deny(unsafe_code)]

mod blobs;
mod chat;
mod directory;
mod echo;
mod http;
mod keys;
mod mediator;
mod rendezvous;
mod state;

use std::{env, io, net::SocketAddr, path::PathBuf, sync::Arc};

use tokio::{
    io::{AsyncRead, AsyncWrite, BufReader},
    net::TcpListener,
};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::{WebSocketStream, tungstenite::protocol::Role};

const TLS_PORT: u16 = 8443;
const CHAT_PORT: u16 = 5222;

struct Servers {
    state: Arc<state::State>,
    blobs: blobs::Blobs,
    chat: Arc<chat::Chat>,
    mediator: Arc<mediator::Mediator>,
    rendezvous: Arc<rendezvous::Rendezvous>,
}

impl Servers {
    /// One TLS connection: requests until it closes, or a WebSocket.
    async fn connection(
        self: Arc<Self>,
        stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    ) -> io::Result<()> {
        let mut stream = BufReader::new(stream);
        while let Some(request) = http::read_request(&mut stream).await? {
            let host = request
                .host()
                .strip_suffix(keys::DOMAIN)
                .unwrap_or_default()
                .to_owned();
            let host = host.trim_end_matches('.');
            if request.is_websocket() {
                http::accept_websocket(&mut stream, &request).await?;
                let socket = WebSocketStream::from_raw_socket(stream, Role::Server, None).await;
                match host {
                    "mediator" => {
                        Arc::clone(&self.mediator)
                            .serve(socket, &request.target)
                            .await
                    }
                    "rendezvous" => {
                        Arc::clone(&self.rendezvous)
                            .serve(socket, request.target.clone())
                            .await
                    }
                    _ => println!("no WebSocket for the host {host}"),
                }
                return Ok(());
            }
            let response = match host {
                "directory" => directory::handle(&self.state, &request),
                "blob" => self.blobs.handle(&request, false),
                "blobmirror" => self.blobs.handle(&request, true),
                // No Threema Safe here: the app says it can't reach the server.
                _ => http::Response::status(404),
            };
            http::write_response(&mut stream, response).await?;
        }
        Ok(())
    }
}

fn tls(keys: &keys::Keys) -> io::Result<TlsAcceptor> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![keys.leaf.clone()], keys.leaf_key.clone_key())
        .map_err(io::Error::other)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(TlsAcceptor::from(Arc::new(config)))
}

async fn serve(dir: PathBuf) -> io::Result<()> {
    let keys = keys::load_or_make(&dir)?;
    let state = Arc::new(state::State::load(&dir)?);
    let echo = echo::Echo::load_or_make(&dir, &state)?;
    let chat = Arc::new(
        chat::Chat::new(libthreema::common::keys::ClientKey::from(
            *keys.chat.as_bytes(),
        ))
        .with_echo(echo, Arc::clone(&state)),
    );
    let servers = Arc::new(Servers {
        blobs: blobs::Blobs::new(dir.join("blobs"))?,
        mediator: Arc::new(mediator::Mediator::new(
            Arc::clone(&state),
            Arc::clone(&chat),
        )),
        rendezvous: Arc::default(),
        chat: Arc::clone(&chat),
        state,
    });
    let acceptor = tls(&keys)?;
    let https = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], TLS_PORT))).await?;
    let csp = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], CHAT_PORT))).await?;
    println!("listening on {TLS_PORT} (HTTPS, WebSockets) and {CHAT_PORT} (chat server)");

    let chat_servers = Arc::clone(&servers);
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = csp.accept().await else {
                continue;
            };
            let _ = stream.set_nodelay(true);
            let chat = Arc::clone(&chat_servers.chat);
            tokio::spawn(async move {
                if let Err(error) = chat.serve(stream, false).await {
                    println!("chat: connection ended: {error}");
                }
            });
        }
    });
    loop {
        let (stream, _) = https.accept().await?;
        let _ = stream.set_nodelay(true);
        let acceptor = acceptor.clone();
        let servers = Arc::clone(&servers);
        tokio::spawn(async move {
            match acceptor.accept(stream).await {
                Ok(stream) => {
                    if let Err(error) = servers.connection(stream).await
                        && error.kind() != io::ErrorKind::UnexpectedEof
                    {
                        println!("https: connection ended: {error}");
                    }
                }
                Err(error) => println!("tls: {error}"),
            }
        });
    }
}

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let dir = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "target/fake-servers".to_owned()),
    );
    match command.as_str() {
        "keys" => keys::load_or_make(&dir).map(|_| println!("keys in {}", dir.display())),
        "serve" => tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?
            .block_on(serve(dir)),
        _ => {
            eprintln!("usage: threesea-fake-servers keys|serve [DIR]");
            std::process::exit(2);
        }
    }
}
