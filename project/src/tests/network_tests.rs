#[cfg(test)]
mod tests {
    use crate::*;
    use crate::test_util::*;


    #[tokio::test]
    async fn test_2_peer_setup() {
        let peers = create_peers(2).await;
        start_peers(&peers).await;

        let p2_addr = peers[1].get_listen_addr().await;

        peer_connect(&peers[0], p2_addr.port()).await;

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        verify_connected(&peers).await;
    }

    #[tokio::test]
    async fn test_get_peerlist_3_peers() {
        let peers = create_peers(3).await;
        start_peers(&peers).await;

        let p0_id = peers[0].id.clone();
        let p0_addr = peers[0].get_listen_addr().await;
        peer_connect(&peers[1], p0_addr.port()).await;
        peer_connect(&peers[2], p0_addr.port()).await;

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        verify_connected(&peers[..2]).await;
        verify_connected(&[peers[0].clone(), peers[2].clone()]).await;

        let msg = Message::GetPeerList(peers[1].id.clone());
        peers[1].send(msg, &p0_id).await.expect("Could not send GetPeerList");

        let msg = Message::GetPeerList(peers[2].id.clone());
        peers[2].send(msg, &p0_id).await.expect("Could not send GetPeerList");

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        verify_connected(&peers).await;
    }

    #[tokio::test]
    async fn test_get_peerlist_10_peers() {
        let peers = create_peers(10).await;
        start_peers(&peers).await;

        let p0_addr = peers[0].get_listen_addr().await;
        let p0_id = peers[0].id.clone();
        for p in peers.iter().skip(1) {
            peer_connect(p, p0_addr.port()).await;
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        for p in peers.iter().skip(1) {
            verify_connected(&[peers[0].clone(), p.clone()]).await;

            let msg = Message::GetPeerList(p.id.clone());
            p.send(msg, &p0_id).await.expect("Could not send GetPeerList");
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        verify_connected(&peers).await;
    }
}
