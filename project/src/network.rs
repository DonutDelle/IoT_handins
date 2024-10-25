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
    tx: Sender<ChannelMsg>,
}

impl SocketHandler {
    pub fn new(return_channel: Sender<ChannelMsg>) -> Self {
        SocketHandler {
            socket_map: HashMap::new(),
            id_map: HashMap::new(),
            tx: return_channel
        }
    }

    #[instrument(skip_all)]
    pub async fn add_peer(&mut self, id: &Uuid, listen_addr: SocketAddr) -> Result<()> {
        debug!("Connecting to {}", listen_addr);
        // if !self.socket_map.contains_key(listen_addr) {
        //     self.connect(listen_addr).await?
        // }
        self.id_map.insert(*id, listen_addr);
        //self.socket_map.insert(listen_addr, v);
        info!("Added peer {}", id);
        debug!("Updated id_map: {:?}", self.id_map);
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn get_peer_set(&self) -> HashMap<Uuid, SocketAddr> {
        self.id_map.clone()
    }

    #[instrument(skip_all)]
    pub async fn connect(&mut self, listen_addr: &SocketAddr) -> Result<()> {
        let mut tries = 0;
        let stream = loop {
            match TcpStream::connect(&listen_addr).await {
                Ok(stream) => break Ok(stream),
                e @ Err(_) => {
                    warn!("Failed to connect to {}. Retrying...", listen_addr);
                    tries += 1;
                    if tries >= 3 {
                        error!("Failed to connect to {}. Giving up.", listen_addr);
                        break e;
                    };
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
        }?;

        self.socket_map.insert(*listen_addr, stream);
        debug!("Succesfully connected to: {}", listen_addr);
        debug!("socket map: {:?}", self.socket_map);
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
    async fn handle_socket(socket: TcpStream, sender: Sender<ChannelMsg>) -> Result<()>{
        let mut buf: String = String::new();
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
                    let ch_msg: ChannelMsg = (msg, peer_addr);
                    sender.send(ch_msg).await?;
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

