use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncWriteExt, AsyncReadExt};

#[tokio::main]
async fn main() {
    println!("Hello, world!");

    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();

    loop {
        let (socket, addr) = listener.accept().await.unwrap();
        println!("Accepted connection from: {}", addr);

        tokio::spawn(async move {
            handle_socket(socket).await;
        });
        
    }
}

async fn handle_socket(mut socket: TcpStream) {
    let _ = socket.write_all(b"Hello from Rust!\n").await;

    loop {
        let mut buf: Vec<u8> = vec![];

        socket.read_buf(&mut buf).await.expect("Failed to read data");
        if buf.is_empty() {
            break;
        }
        socket.write_all(&buf).await.expect("Failed to write data");
    }
    println!("Connection closed");
}

