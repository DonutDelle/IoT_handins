#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use crate::*;

    async fn verify_connected(peers: &[Arc<Peer>]) {
        for p in peers.iter() {
            util::verify_consistency(p).await;
        }

        let mut p_sets: Vec<HashSet<String>> = vec![];
        for p in peers.iter() {
            p_sets.push(p.peer_set.lock().await.clone());
        }
        
        p_sets.iter()
            .map(|ps| ps.len())
            .for_each(|len| assert_eq!(len, peers.len() - 1));
    }

    #[tokio::test]
    async fn test_2_peer_setup() {
        let peers = util::create_peers(2);

        for p in peers.iter() {
            let p_clone = p.clone();
            p_clone.start().await.expect("Could not start peer");
        }

        let p2_addr = peers[1].get_listen_addr().await;
        let p1_clone = peers[0].clone();
        tokio::spawn(async move {
            let _ = p1_clone.connect("127.0.0.1", p2_addr.port()).await;
        });

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        verify_connected(&peers).await;
    }
}
