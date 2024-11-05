use crate::*;

pub fn create_peers(count: usize) -> Vec<Arc<Peer>> {
    (0..count).map(|_| Arc::new(Peer::new(0,None))).collect()
}

pub async fn verify_consistency(peer: &Peer) {
    let peer_set = peer.peer_set.lock().await.clone();
    let id_map = peer.get_id_map().await;
    let socket_map = peer.get_socket_map_keys().await;

    for id in peer_set.iter() {
        assert!(id_map.contains_key(id));
        let addr = id_map.get(id).unwrap();
        assert!(socket_map.contains(addr));
    }
}
