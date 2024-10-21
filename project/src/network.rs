use color_eyre::eyre::Result;
use std::collections::HashMap;
use std::net::SocketAddr;
use tokio::io::{AsyncWriteExt, BufReader, AsyncBufReadExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, error, info, instrument, warn};
use uuid::Uuid;

use crate::messages::*;

#[derive(Debug)]
pub struct SocketHandler {
    pub socket_map: HashMap<SocketAddr, TcpStream>,
    pub id_map: HashMap<Uuid, SocketAddr>,
}

impl SocketHandler {
    pub fn new() -> Self {
        SocketHandler {
            socket_map: HashMap::new(),
            id_map: HashMap::new(),
        }
    }

    pub fn add_peer(&mut self, id: &Uuid, socket_addr: &SocketAddr) {
        if self.socket_map.get(socket_addr).is_none() {
            self.connect(&socket_addr);
        }
        self.id_map.insert(*id, *socket_addr);
    }

    pub fn get_peer_set(&self) -> HashMap<Uuid, SocketAddr> {
        self.id_map.clone()
    }

    pub async fn connect(&mut self, socket_addr: &SocketAddr) -> Result<()> {
        let mut retries = 0;
        let stream = loop {
            match TcpStream::connect(&socket_addr).await {
                Ok(stream) => break Ok(stream),
                e @ Err(_) => {
                    if retries > 3 {
                        break e;
                    };
                    retries += 1;
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
        }?;

        self.socket_map
            .insert(socket_addr.clone(), stream);
        Ok(())
    }

    pub async fn send(&mut self, message: Message, dst: &SocketAddr) -> Result<()> {
        let mut dto_json = serde_json::to_string(&message)?;
        dto_json.push_str("\n");

        self.socket_map
            .get_mut(dst)
            .unwrap()
            .write_all(&dto_json.into_bytes())
            .await?;

        Ok(())
    }

    pub async fn listen(&mut self, dst: &SocketAddr) -> Result<()> {
        let listener: TcpListener = TcpListener::bind(dst).await?;

        loop {
            let (socket, addr): (TcpStream, SocketAddr) = listener.accept().await?;
            debug!("Accepted connection from: {}", addr);
            tokio::spawn(async move {
                Self::handle_socket(socket).await
            });
        }
    }

    async fn handle_socket(socket: TcpStream) -> Result<()>{
        info!("Handling {:?}", socket);
        let mut buf = String::new();
        let peer_addr = socket.peer_addr()?;
        let mut reader = BufReader::new(socket);

        loop {
            if let Ok(0) = reader.read_line(&mut buf).await {
                warn!("Connection closed by peer: {}", peer_addr);
                return Ok(());
            }

            let msg: Message = match serde_json::from_str(&buf) {
                Ok(msg) => msg,
                Err(e) => {
                    error!("Failed to parse message. Reason: {}, message: {}", e, buf);
                    continue;
                }
            };

            info!("Received message: {:?}", msg);
        }
    }
}

