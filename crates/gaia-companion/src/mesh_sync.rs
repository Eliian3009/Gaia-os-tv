//! GAIA-TV OS — Synchronisation Multi-TV LAN (GAIA Mesh & Multi-Room NTP, Lot 19.1)

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshPeer {
    pub device_id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub clock_offset_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplicatedWatchItem {
    pub target: String,
    pub lamport_ts: u64,
    pub origin_device: String,
}

/// Fusionne deux listes WatchNext / file média par horloge logique de Lamport (CRDT Last-Writer-Wins).
pub fn merge_watch_items(
    local: &[ReplicatedWatchItem],
    remote: &[ReplicatedWatchItem],
) -> Vec<ReplicatedWatchItem> {
    let mut merged: Vec<ReplicatedWatchItem> = local.to_vec();
    for r in remote {
        if let Some(existing) = merged.iter_mut().find(|x| x.target == r.target) {
            if r.lamport_ts > existing.lamport_ts
                || (r.lamport_ts == existing.lamport_ts && r.origin_device > existing.origin_device)
            {
                *existing = r.clone();
            }
        } else {
            merged.push(r.clone());
        }
    }
    merged.sort_by(|a, b| b.lamport_ts.cmp(&a.lamport_ts).then_with(|| a.target.cmp(&b.target)));
    merged
}

/// Calcule l'instant de démarrage local (en ms) pour une lecture multi-room synchronisée NTP (`< 5 ms`).
pub fn compute_local_start_ms(
    target_ntp_ms: u64,
    local_clock_offset_ms: i64,
) -> u64 {
    (target_ntp_ms as i128 - local_clock_offset_ms as i128).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_lww_merge_is_commutative_and_multiroom_ntp_aligns_start() {
        let a = vec![ReplicatedWatchItem {
            target: "app:netflix".into(),
            lamport_ts: 10,
            origin_device: "tv-salon".into(),
        }];
        let b = vec![
            ReplicatedWatchItem {
                target: "app:netflix".into(),
                lamport_ts: 12,
                origin_device: "tv-chambre".into(),
            },
            ReplicatedWatchItem {
                target: "wad:DOOM.WAD".into(),
                lamport_ts: 11,
                origin_device: "gaia-pc".into(),
            },
        ];
        let ab = merge_watch_items(&a, &b);
        let ba = merge_watch_items(&b, &a);
        assert_eq!(ab, ba);
        assert_eq!(ab.len(), 2);
        assert_eq!(ab[0].origin_device, "tv-chambre");

        let peer = MeshPeer {
            device_id: "tv-2".into(),
            name: "Chambre".into(),
            ip: "192.168.2.22".into(),
            port: 8080,
            clock_offset_ms: 14,
        };
        assert_eq!(compute_local_start_ms(10_000, peer.clock_offset_ms), 9_986);
    }
}
