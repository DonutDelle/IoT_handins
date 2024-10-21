use color_eyre::eyre::Result;
use std::collections::HashMap;
use std::net::SocketAddr;
use tokio::io::{AsyncWriteExt, BufReader, AsyncBufReadExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, error, info, instrument, warn};
use uuid::Uuid;
use tokio::sync::mpsc::Sender;

use crate::messages::*;

#[derive(Debug)]
pub struct SocketHandler {
    socket_map: HashMap<SocketAddr, TcpStream>,
    id_map: HashMap<Uuid, SocketAddr>,
    tx: Sender<(Message, SocketAddr)>,
}

impl SocketHandler {
    pub fn new(return_channel: Sender<(Message, SocketAddr)>) -> Self {
        SocketHandler {
            socket_map: HashMap::new(),
            id_map: HashMap::new(),
            tx: return_channel
        }
    }

    #[instrument(skip_all)]
    pub async fn add_peer(&mut self, id: &Uuid, socket_addr: &SocketAddr) {
        if !self.socket_map.contains_key(socket_addr) {
            let _ = self.connect(socket_addr).await;
        }
        self.id_map.insert(*id, *socket_addr);
        info!("Added peer {}", id);
        debug!("Updated peer set: {:?}", self.id_map);
    }

    #[instrument(skip_all)]
    pub async fn get_peer_set(&self) -> HashMap<Uuid, SocketAddr> {
        self.id_map.clone()
    }

    #[instrument(skip_all)]
    pub async fn connect(&mut self, socket_addr: &SocketAddr) -> Result<()> {
        let mut tries = 0;
        let stream = loop {
            match TcpStream::connect(&socket_addr).await {
                Ok(stream) => break Ok(stream),
                e @ Err(_) => {
                    warn!("Failed to connect to {}. Retrying...", socket_addr);
                    tries += 1;
                    if tries >= 3 {
                        error!("Failed to connect to {}. Giving up.", socket_addr);
                        break e;
                    };
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
        }?;

        self.socket_map.insert(*socket_addr, stream);
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn send(&mut self, message: Message, dst: &SocketAddr) -> Result<()> {
        let mut dto_json = serde_json::to_string(&message)?;
        dto_json.push('\n');

        self.socket_map
            .get_mut(dst)
            .unwrap()
            .write_all(&dto_json.into_bytes())
            .await?;

        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn listen(&mut self, dst: &SocketAddr) -> Result<()> {
        let listener: TcpListener = TcpListener::bind(dst).await?;
        info!("Listening on: {}", dst);
        let tx = self.tx.clone();
        tokio::spawn(async move {
            loop {
                let (socket, addr): (TcpStream, SocketAddr) = listener.accept().await.expect("Could not listen");
                debug!("Accepted connection from: {}", addr);
                let channel = tx.clone();
                tokio::spawn(async move {
                    Self::handle_socket(socket, channel).await
                });
            }
        });
        Ok(())
    }

    #[instrument(skip_all)]
    async fn handle_socket(socket: TcpStream, sender: Sender<(Message, SocketAddr)>) -> Result<()>{
        let mut buf = String::new();
        let peer_addr = socket.peer_addr()?;
        let mut reader = BufReader::new(socket);

        loop {
            if let Ok(0) = reader.read_line(&mut buf).await {
                warn!("Connection closed by peer: {}", peer_addr);
                return Ok(());
            }

            match serde_json::from_str(&buf) {
                Ok(msg) => {
                    info!("Received message: {:?}", msg);
                    sender.send((msg, peer_addr)).await?;
                    continue;
                },
                Err(e) => {
                    error!("Failed to parse message. Reason: {}, message: {}", e, buf);
                    continue;
                }
            };

        }
    }
}

