use std::collections::HashSet;

use crate::*;

pub fn create_peers(count: usize) -> Vec<Arc<Peer>> {
    (0..count).map(|_| Arc::new(Peer::new(0, None))).collect()
}

pub async fn verify_consistency(peer: &Peer) {
    let id_map = peer.get_id_map().await;
    let socket_map_keys = peer.get_socket_map_keys().await;

    let peer_set = peer.peer_set.lock().await.clone();
    for id in peer_set.iter() {
        assert!(id_map.contains_key(id));
        let addr = id_map.get(id).unwrap();
        assert!(socket_map_keys.contains(addr));
    }
}

pub async fn verify_connected(peers: &[Arc<Peer>]) {
    for p in peers.iter() {
        verify_consistency(p).await;
    }

    let mut p_sets: Vec<HashSet<String>> = vec![];
    for p in peers.iter() {
        p_sets.push(p.peer_set.lock().await.clone());
    }

    for (i, p) in peers.iter().enumerate() {
        for (j, p_set) in p_sets.iter().enumerate() {
            if i == j {
                continue;
            } // Skip self
            assert!(p_set.contains(&p.id));
        }
    }
}

pub async fn start_peers(peers: &[Arc<Peer>]) {
    for p in peers.iter() {
        let p_clone = p.clone();
        p_clone.start().await.expect("Could not start peer");
    }
}

pub async fn peer_connect(peer: &Arc<Peer>, port: u16) {
    let p_clone = peer.clone();
    tokio::spawn(async move {
        let _ = p_clone.connect("127.0.0.1", port).await;
    });
}
