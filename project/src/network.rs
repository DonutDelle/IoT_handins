use color_eyre::eyre::Result;
use tokio::sync::{mpsc, Mutex};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncWriteExt, BufReader, AsyncBufReadExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tracing::{debug, error, info, instrument, warn};
use tokio::sync::mpsc::{Sender, Receiver};

use crate::messages::*;

#[derive(Debug)]
pub struct SocketHandler {
    pub socket_tx_map: Arc<Mutex<HashMap<SocketAddr, Sender<Message>>>>,
    pub id_map: Mutex<HashMap<String, SocketAddr>>,
    owner_id: PeerID,
    peer_tx: Sender<ChannelMsg>,
}

impl SocketHandler {
    pub fn new(owner_id: PeerID, return_channel: Sender<ChannelMsg>) -> Self {
        SocketHandler {
            socket_tx_map: Arc::new(Mutex::new(HashMap::new())),
            id_map: Mutex::new(HashMap::new()),
            owner_id,
            peer_tx: return_channel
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

        let mut lock = self.socket_tx_map.lock().await;
        let socket_tx = lock
            .remove(&socket_addr)
            .unwrap_or_else(|| panic!("Could not find socket for peer {}", id))
            .clone();
        lock.insert(listen_addr, socket_tx);
        debug!("updated socket map: {:?}", lock.keys());
        drop(lock);
        
        self.add_to_id_map(id.clone(), listen_addr).await?;
        debug!("Updated id_map: {:?}", self.id_map.lock().await);
        info!("Added peer {}", id);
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
        let (socket_tx, socket_rx) = mpsc::channel(32);
        self.socket_tx_map.lock().await.insert(*listen_addr, socket_tx);

        let peer_channel = self.peer_tx.clone();
        let listen_addr = *listen_addr;
        let oid = self.owner_id.clone();
        debug!("Succesfully connected to: {}", listen_addr);
        tokio::spawn(async move {
            Self::handle_socket_read(rd_half, peer_channel, listen_addr, oid).await
        });

        tokio::spawn(async move {
            Self::handle_socket_write(wr_half, socket_rx, &listen_addr).await
        });

        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn send(&mut self, message: Message, dst: &SocketAddr) -> Result<()> {
        let mut dto_json = serde_json::to_string(&message)?;
        dto_json.push('\n');

        let lock = self.socket_tx_map.lock().await;
        let tx = lock.get(dst)
            .unwrap_or_else(|| panic!("No key {} in socket map!", dst))
            .clone();
        drop(lock);

        tx.send(message).await?;
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.owner_id))]
    pub async fn listen(&mut self, dst: &SocketAddr) -> Result<SocketAddr> {
        let listener: TcpListener = TcpListener::bind(dst).await?;
        let listen_addr = listener.local_addr().unwrap();
        info!("Listening on: {}", listen_addr);
        let tx = self.peer_tx.clone();
        let socket_map = self.socket_tx_map.clone(); // Cloning the Arc so its fine!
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
        socket_map: Arc<Mutex<HashMap<SocketAddr, Sender<Message>>>>
    ) -> Result<()> {
        loop {
            let (socket, addr): (TcpStream, SocketAddr) = listener.accept().await.expect("Could not listen");
            debug!("Accepted connection from: {}", addr);
            let peer_tx = tx.clone();
            let (rd_half, wr_half) = socket.into_split();
            let (socket_tx, socket_rx) = mpsc::channel(32);
            socket_map.lock().await.insert(addr, socket_tx);
            let oid = owner_id.clone();
            tokio::spawn(async move {
                Self::handle_socket_read(rd_half, peer_tx, addr, oid).await
            });

            tokio::spawn(async move {
                Self::handle_socket_write(wr_half, socket_rx, &addr).await
            });
        }
    }

    async fn handle_socket_write(mut wr_half: OwnedWriteHalf, mut rx: Receiver<Message>, dst: &SocketAddr) -> Result<()> {
        loop {
            let msg = rx.recv().await.expect("Channel closed!?");
            let mut dto_json = serde_json::to_string(&msg)?;
            dto_json.push('\n');
            wr_half.write_all(dto_json.as_bytes()).await?;
            wr_half.flush().await?;
            debug!("Sent {:?} to {}", msg, dst);
        }
    }

    #[instrument(skip_all, fields(id = owner_id))]
    async fn handle_socket_read(rd_half: OwnedReadHalf, tx: Sender<ChannelMsg>, peer_addr: SocketAddr, owner_id: PeerID) -> Result<()>{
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

