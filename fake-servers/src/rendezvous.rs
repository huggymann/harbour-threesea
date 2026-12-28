// SPDX-License-Identifier: AGPL-3.0-only
//! The fake rendezvous relay: the two WebSockets of one path are joined, and every message of one
//! goes to the other, as it is. What the first sends before the second comes waits for it.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use futures_util::{SinkExt as _, StreamExt as _};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::mpsc,
};
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};

type Channel = (
    mpsc::UnboundedSender<Message>,
    mpsc::UnboundedReceiver<Message>,
);

#[derive(Default)]
pub struct Rendezvous {
    /// Path → what the second side of it sends with and hears from.
    waiting: Mutex<HashMap<String, Channel>>,
}

impl Rendezvous {
    pub async fn serve<S: AsyncRead + AsyncWrite + Unpin>(
        self: Arc<Self>,
        mut socket: WebSocketStream<S>,
        path: String,
    ) {
        let (to_other, mut from_other) = {
            let mut waiting = self.waiting.lock().expect("rendezvous");
            if let Some(first) = waiting.remove(&path) {
                println!("rendezvous: joined");
                first
            } else {
                let (second_to_first, first_hears) = mpsc::unbounded_channel();
                let (first_to_second, second_hears) = mpsc::unbounded_channel();
                waiting.insert(path.clone(), (second_to_first, second_hears));
                (first_to_second, first_hears)
            }
        };
        loop {
            tokio::select! {
                message = from_other.recv() => match message {
                    Some(message) => {
                        if socket.send(message).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                },
                incoming = socket.next() => match incoming {
                    Some(Ok(message @ (Message::Binary(_) | Message::Text(_)))) => {
                        let _ = to_other.send(message);
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                },
            }
        }
        let _ = socket.close(None).await;
        // A first side that leaves alone takes its place with it.
        let mut waiting = self.waiting.lock().expect("rendezvous");
        if waiting
            .get(&path)
            .is_some_and(|(to_first, _)| to_first.is_closed())
        {
            waiting.remove(&path);
        }
    }
}
