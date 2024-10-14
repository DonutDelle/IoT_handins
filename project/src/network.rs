use color_eyre::eyre::Result;
use std::collections::HashMap;
use std::net::SocketAddr;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

use crate::messages::*;

#[derive(Debug)]
pub struct SocketHandler {
    pub socket_map: HashMap<SocketAddr, TcpStream>,
}

impl SocketHandler {
    pub fn new() -> Self {
        SocketHandler {
            socket_map: HashMap::new(),
        }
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
            // .lock()
            // .expect("Could not get peer set lock")
            .insert(socket_addr.clone(), stream);
        Ok(())
    }

    pub async fn send(&mut self, message: Message, dst: &SocketAddr) -> Result<()> {
        let mut dto_json = serde_json::to_string(&message)?;
        dto_json.push_str("\n");

        self.socket_map
            // .lock()
            // .expect("Could not get peer set lock")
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
        }
    }
}

