use color_eyre::eyre::Result;
use tokio::sync::Mutex;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncWriteExt, BufReader, AsyncBufReadExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tracing::{debug, error, info, instrument, warn};
use tokio::sync::mpsc::Sender;

use crate::messages::*;

#[derive(Debug)]
pub struct SocketHandler {
    pub socket_map: Arc<Mutex<HashMap<SocketAddr, OwnedWriteHalf>>>,
    pub id_map: Mutex<HashMap<String, SocketAddr>>,
    owner_id: PeerID,
    tx: Sender<ChannelMsg>,
}

impl SocketHandler {
    pub fn new(owner_id: PeerID, return_channel: Sender<ChannelMsg>) -> Self {
        SocketHandler {
            socket_map: Arc::new(Mutex::new(HashMap::new())),
            id_map: Mutex::new(HashMap::new()),
            owner_id,
            tx: return_channel
        }
    }

    pub async fn add_to_id_map(&mut self, id: String, listen_addr: SocketAddr) -> Result<()> {
        self.id_map.lock().await.insert(id, listen_addr);
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn get_peer_map(&self) -> HashMap<String, SocketAddr> {
        self.id_map.lock().await.clone()
    }

    #[instrument(skip_all)]
    pub async fn get_peer_addr(&self, id: &str) -> Option<SocketAddr> {
        self.id_map.lock().await.get(id).cloned()
    }


    #[instrument(skip_all)]
    pub async fn add_peer(&mut self, id: String, listen_addr: SocketAddr, socket_addr: SocketAddr) -> Result<()> {
        debug!("Connecting to {}", listen_addr);
        let socket = self.socket_map.lock().await
            .remove(&socket_addr)
            .unwrap_or_else(|| panic!("Could not find socket for peer {}", id));
            
        self.socket_map.lock().await.insert(listen_addr, socket);
        self.add_to_id_map(id.clone(), listen_addr).await?;
        info!("Added peer {}", id);
        debug!("Updated id_map: {:?}", self.id_map.lock().await);
        debug!("socket map: {:?}", self.socket_map.lock().await);
        Ok(())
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
        
        let (rd_half, wr_half) = stream.into_split();
        self.socket_map.lock().await.insert(*listen_addr, wr_half);
        let channel = self.tx.clone();
        let listen_addr = *listen_addr;
        let oid = self.owner_id.clone();
        debug!("Succesfully connected to: {}", listen_addr);
        tokio::spawn(async move {
            Self::handle_socket(rd_half, channel, listen_addr, oid).await
        });
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn send(&mut self, message: Message, dst: &SocketAddr) -> Result<()> {
        let mut dto_json = serde_json::to_string(&message)?;
        dto_json.push('\n');

        let mut writer_lock = self.socket_map.lock().await;

        let writer = writer_lock.get_mut(dst)
            .unwrap_or_else(|| panic!("No key {} in socket map!", dst));

        writer.write_all(&dto_json.into_bytes()).await?;
        writer.flush().await?;

        debug!("Sent {:?} to {}", message, dst);

        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.owner_id))]
    pub async fn listen(&mut self, dst: &SocketAddr) -> Result<SocketAddr> {
        let listener: TcpListener = TcpListener::bind(dst).await?;
        let listen_addr = listener.local_addr().unwrap();
        info!("Listening on: {}", listen_addr);
        let tx = self.tx.clone();
        let socket_map = self.socket_map.clone();
        let oid = self.owner_id.clone();
        tokio::spawn(async move {
            Self::listen_loop(oid, listener, tx, socket_map).await
        });
        Ok(listen_addr)
    }

    #[instrument(skip_all, fields(id = owner_id))]
    async fn listen_loop(
        owner_id: PeerID,
        listener: TcpListener,
        tx: Sender<ChannelMsg>,
        socket_map: Arc<Mutex<HashMap<SocketAddr, OwnedWriteHalf>>>
    ) -> Result<()> {
        loop {
            let (socket, addr): (TcpStream, SocketAddr) = listener.accept().await.expect("Could not listen");
            debug!("Accepted connection from: {}", addr);
            let channel = tx.clone();
            let (rd_half, wr_half) = socket.into_split();
            socket_map.lock().await.insert(addr, wr_half);
            let oid = owner_id.clone();
            tokio::spawn(async move {
                Self::handle_socket(rd_half, channel, addr, oid).await
            });
        }
    }


    #[instrument(skip_all, fields(id = owner_id))]
    async fn handle_socket(rd_half: OwnedReadHalf, tx: Sender<ChannelMsg>, peer_addr: SocketAddr, owner_id: PeerID) -> Result<()>{
        let mut buf: String = String::new();
        let mut reader = BufReader::new(rd_half);

        loop {
            if let Ok(0) = reader.read_line(&mut buf).await {
                warn!("Connection closed by peer {}", peer_addr);
                return Ok(());
            }

            match serde_json::from_str(&buf) {
                Ok(msg) => {
                    let ch_msg: ChannelMsg = (msg, peer_addr);
                    tx.send(ch_msg).await?;
                },
                Err(e) => {
                    error!("Failed to parse message. Reason: {}, message: {}", e, buf);
                }
            };

            buf.clear();

        }
    }
}

