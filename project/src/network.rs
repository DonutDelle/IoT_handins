use color_eyre::eyre::{eyre, Result};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{Sender, UnboundedReceiver, UnboundedSender};
use tokio::sync::{mpsc, Mutex};
use tracing::{debug, error, info, instrument, warn};

use crate::messages::*;

type SocketTxMap = HashMap<PeerID, UnboundedSender<Message>>;

#[derive(Debug)]
pub struct SocketHandler {
    pub socket_tx_map: Arc<Mutex<SocketTxMap>>,
    pub id_map: Arc<Mutex<HashMap<PeerID, SocketAddr>>>,
    owner_id: PeerID,
    peer_tx: Sender<ChannelMsg>,
}

impl SocketHandler {
    #[instrument(skip_all)]
    pub fn new(owner_id: PeerID, return_channel: Sender<ChannelMsg>) -> Self {
        SocketHandler {
            socket_tx_map: Arc::new(Mutex::new(HashMap::new())),
            id_map: Arc::new(Mutex::new(HashMap::new())),
            owner_id,
            peer_tx: return_channel,
        }
    }

    #[instrument(skip_all)]
    pub async fn add_to_id_map(&mut self, id: PeerID, listen_addr: &SocketAddr) -> Result<()> {
        self.id_map.lock().await.insert(id, *listen_addr);
        debug!("Updated id_map: {:?}", self.id_map.lock().await);
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn get_peer_map(&self) -> HashMap<PeerID, SocketAddr> {
        self.id_map.lock().await.clone()
    }

    #[instrument(skip_all)]
    pub async fn get_peer_addr(&self, id: &str) -> Option<SocketAddr> {
        self.id_map.lock().await.get(id).cloned()
    }

    #[instrument(skip_all)]
    pub async fn add_peer(&mut self, id: PeerID, listen_addr: &SocketAddr) -> Result<()> {
        debug!("Connecting to {}", listen_addr);
        self.add_to_id_map(id.clone(), listen_addr).await?;
        info!("Added peer {}", id);
        Ok(())
    }

    #[instrument(skip_all)]
    pub async fn connect(&mut self, target_listen_addr: &SocketAddr, own_listen_addr: &SocketAddr) -> Result<PeerID> {
        let mut tries = 0;
        let stream = loop {
            match TcpStream::connect(&target_listen_addr).await {
                Ok(stream) => break Ok(stream),
                e @ Err(_) => {
                    warn!("Failed to connect to {}. Retrying...", target_listen_addr);
                    tries += 1;
                    if tries >= 3 {
                        error!("Failed to connect to {}. Giving up.", target_listen_addr);
                        break e;
                    };
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
        }?;

        let (mut rd_half, wr_half) = stream.into_split();
        let (socket_tx, socket_rx) = mpsc::unbounded_channel();

        let oid = self.owner_id.clone();
        tokio::spawn(async move {
            Self::handle_socket_write(wr_half, socket_rx, &"Unknown".to_string(), oid).await
        });

        let msg = Message::Connect(self.owner_id.clone(), *own_listen_addr);
        socket_tx.send(msg)?;

        let id = 'block: {
            let mut len_buf = vec![0u8; 8];
            let _ = rd_half.read_exact(&mut len_buf).await;
            let len: usize = bincode::deserialize(&len_buf).unwrap();

            let mut buf = vec![0u8; len];

            if let Ok(0) = rd_half.read_exact(&mut buf).await {
                return Err(eyre!("Did not receive ConnectRespnose message from peer!"));
            }

            match bincode::deserialize(&buf) {
                Ok(Message::ConnectResponse(id, _listen_addr)) => break 'block id,
                Ok(msg) => {
                    panic!("Unexpected message: {:?}", msg);
                }
                Err(e) => {
                    panic!(
                        "Failed to parse message. Reason: {}, message: {:#?}",
                        e, buf
                    );
                }
            };
        };

        self.add_to_id_map(id.clone(), target_listen_addr).await?;
        let mut lock = self.socket_tx_map.lock().await;
        lock.insert(id.clone(), socket_tx);

        let peer_channel = self.peer_tx.clone();
        let listen_addr = *target_listen_addr;
        let oid = self.owner_id.clone();
        let idc = id.clone();
        debug!("Succesfully connected to: {}", listen_addr);
        tokio::spawn(
            async move { Self::handle_socket_read(rd_half, peer_channel, &idc, oid).await },
        );

        Ok(id)
    }

    #[instrument(skip_all)]
    pub async fn send(&mut self, message: Message, dst: &PeerID) -> Result<()> {
        let lock = self.socket_tx_map.lock().await;
        let tx = lock
            .get(dst)
            .unwrap_or_else(|| panic!("No key {} in socket map!", dst))
            .clone();

        tx.send(message)?;
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.owner_id))]
    pub async fn listen(&mut self, dst: &SocketAddr) -> Result<SocketAddr> {
        let listener: TcpListener = TcpListener::bind(dst).await?;
        let listen_addr = listener.local_addr().unwrap();
        info!("Listening on: {}", listen_addr);
        let tx = self.peer_tx.clone();
        let socket_map = self.socket_tx_map.clone(); // Cloning the Arc so its fine!
        let id_map = self.id_map.clone();
        let oid = self.owner_id.clone();
        tokio::spawn(async move { Self::listen_loop(oid, listener, tx, socket_map, id_map).await });
        Ok(listen_addr)
    }

    #[instrument(skip_all, fields(id = owner_id))]
    async fn listen_loop(
        owner_id: PeerID,
        listener: TcpListener,
        tx: Sender<ChannelMsg>,
        socket_tx_map: Arc<Mutex<SocketTxMap>>,
        id_map: Arc<Mutex<HashMap<PeerID, SocketAddr>>>,
    ) -> Result<()> {
        loop {
            let (socket, addr): (TcpStream, SocketAddr) =
                listener.accept().await.expect("Could not listen");
            debug!("Accepted connection from: {}", addr);
            let peer_tx = tx.clone();
            let (mut rd_half, wr_half) = socket.into_split();
            let (socket_tx, socket_rx) = mpsc::unbounded_channel();

            let (id, listen_addr) = 'block: {
                let mut len_buf = vec![0u8; 8];
                let _ = rd_half.read_exact(&mut len_buf).await;
                let len: usize = bincode::deserialize(&len_buf).unwrap();

                let mut buf = vec![0u8; len];

                if let Ok(0) = rd_half.read_exact(&mut buf).await {
                    return Err(eyre!("Did not receive connect message from peer!"));
                }

                match bincode::deserialize(&buf) {
                    Ok(Message::Connect(id, listen_addr)) => {
                        debug!("Received Connect message from: {}", id);
                        break 'block (id, listen_addr);
                    }
                    Ok(msg) => {
                        panic!("Unexpected message: {:?}", msg);
                    }
                    Err(e) => {
                        panic!(
                            "Failed to parse message. Reason: {}, message: {:#?}",
                            e, buf
                        );
                    }
                };
            };
            let msg = Message::ConnectResponse(owner_id.clone(), addr);
            socket_tx.send(msg)?;

            socket_tx_map.lock().await.insert(id.clone(), socket_tx);
            id_map.lock().await.insert(id.clone(), listen_addr);
            debug!("Updated id_map: {:#?}", id_map.lock().await);

            let oid = owner_id.clone();
            let pid = id.clone();
            tokio::spawn(
                async move { Self::handle_socket_read(rd_half, peer_tx, &pid, oid).await },
            );

            let oid = owner_id.clone();
            let dst_id = id.clone();
            tokio::spawn(async move {
                Self::handle_socket_write(wr_half, socket_rx, &dst_id, oid).await
            });

            let peer_msg = Message::Connect(id.clone(), listen_addr);
            tx.send((peer_msg, id.clone())).await?;
        }
    }

    #[instrument(skip(wr_half, rx))]
    async fn handle_socket_write(
        mut wr_half: OwnedWriteHalf,
        mut rx: UnboundedReceiver<Message>,
        dst: &PeerID,
        owner_id: PeerID,
    ) -> Result<()> {
        loop {
            if let Some(msg) = rx.recv().await {
                let obj = bincode::serialize(&msg)?;
                let len = bincode::serialize(&obj.len())?;

                wr_half.write_all(&len).await?;
                wr_half.write_all(&obj).await?;
                wr_half.flush().await?;
                debug!("Sent {:?} to {}", msg, dst);
            } else {
                error!("Channel closed for {}", dst);
                return Ok(());
            }
        }
    }

    #[instrument(skip_all, fields(id = owner_id))]
    async fn handle_socket_read(
        mut rd_half: OwnedReadHalf,
        tx: Sender<ChannelMsg>,
        peer_id: &PeerID,
        owner_id: PeerID,
    ) -> Result<()> {
        loop {
            let mut len_buf = vec![0u8; 8];
            let _ = rd_half.read_exact(&mut len_buf).await;
            let len: usize = bincode::deserialize(&len_buf).unwrap();

            let mut buf = vec![0u8; len];

            if let Ok(0) = rd_half.read_exact(&mut buf).await {
                return Err(eyre!("Could not read from socket"));
            }

            match bincode::deserialize(&buf) {
                Ok(msg) => {
                    let ch_msg = (msg, peer_id.clone());
                    tx.send(ch_msg).await?;
                }
                Err(e) => {
                    panic!(
                        "Failed to parse message. Reason: {}, message: {:#?}",
                        e, buf
                    );
                }
            };
        }
    }

    
}
