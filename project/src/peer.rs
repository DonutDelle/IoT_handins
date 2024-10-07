use std::collections::HashMap;
use std::net::SocketAddr;
use std::str;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use uuid::Uuid;

use serde::{Serialize, Deserialize};

pub struct Peer {
    pub peer_set: Arc<Mutex<HashMap<Uuid, SocketAddr>>>,
    id: Uuid,
}

#[derive(Serialize, Deserialize, Debug)]
struct PeerDTO {
    peer_set: HashMap<Uuid, SocketAddr>,
    id: Uuid,
}

impl Peer {
    pub fn new() -> Peer {
        Peer {
            peer_set: Arc::new(Mutex::new(HashMap::new())),
            id: Uuid::new_v4(),
        }
    }

    pub async fn start(self: Arc<Self>) {
        self.listen().await;
    }

    async fn listen(self: Arc<Self>) {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:9999")
            .await
            .expect("Failed to bind to address");


        loop {
            let (mut socket, addr): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
            println!("Accepted connection from: {}", addr);
            let wee = self.clone();
            tokio::spawn(async move {
                wee.handle_socket(socket).await;
            });
        }
    }

    pub async fn connect(&self, ip: &str, port: u16) -> Result<(), Box<dyn std::error::Error>> {
        let addr = SocketAddr::new(ip.parse()?, port);

        let socket = TcpSocket::new_v4()?;
        let mut stream = socket.connect(addr).await?;

        let ps = self.peer_set.clone();
        
        let dto = PeerDTO {peer_set: ps.lock().unwrap().clone(), id: self.id};
        let mut msg: Vec<u8> = Vec::new();
        serde_json::to_writer(&mut msg ,&dto).unwrap();

        stream.write_all(&msg).await?;

        Ok(())
    }

    async fn handle_socket(self: Arc<Self>, mut socket: TcpStream) {
        let mut buf = vec![];

        socket
        .read_buf(&mut buf)
        .await
        .expect("Failed to read data");
    
        let msg_string = str::from_utf8(&buf).unwrap();
        let dto: PeerDTO = serde_json::from_str(msg_string).unwrap();
        
        self.peer_set.lock().unwrap().insert(dto.id, socket.peer_addr().unwrap());
        dbg!(&self.peer_set);
    }
}
