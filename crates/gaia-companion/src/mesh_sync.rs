//! GAIA-TV OS — Synchronisation Multi-TV LAN (GAIA Mesh & Multi-Room NTP, Lot 19.1)
//! - Protocole filaire borné `GMSH1|` (`<= 1 400 o`) sans crate externe
//! - Estimateur NTP 4-timestamps (`estimate_ntp_offset_ms`) + calcul de démarrage synchrone
//! - Nœud `GaiaMeshNode` avec fusion CRDT LWW Lamport & expiration TTL des pairs

use std::net::Ipv4Addr;

pub const MESH_BEACON_MAGIC: &str = "GMSH1";
pub const MAX_MESH_BEACON_BYTES: usize = 1400;
pub const MAX_MESH_PEERS: usize = 16;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NtpSample {
    pub offset_ms: i64,
    pub rtt_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshBeacon {
    pub device_id: String,
    pub name: String,
    pub http_port: u16,
    pub lamport_clock: u64,
    pub watch_items: Vec<ReplicatedWatchItem>,
}

/// Vérifie qu'une IP de pair Mesh appartient au LAN RFC 1918 ou loopback (`127.0.0.1`).
pub fn is_safe_lan_peer_ip(ip: &str) -> bool {
    let Ok(addr) = ip.trim().parse::<Ipv4Addr>() else {
        return false;
    };
    let o = addr.octets();
    addr.is_loopback()
        || o[0] == 10
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 172 && (16..=31).contains(&o[1]))
}

/// Estimateur NTP 4-timestamps (`offset = ((t2-t1)+(t3-t4))/2`), rejette tout RTT invalide ou `> 250 ms`.
pub fn estimate_ntp_offset_ms(
    t1_client_tx: i64,
    t2_server_rx: i64,
    t3_server_tx: i64,
    t4_client_rx: i64,
) -> Option<NtpSample> {
    let rtt = (t4_client_rx.checked_sub(t1_client_tx)?)
        .checked_sub(t3_server_tx.checked_sub(t2_server_rx)?)?;
    if !(0..=250).contains(&rtt) {
        return None;
    }
    let a = t2_server_rx.checked_sub(t1_client_tx)?;
    let b = t3_server_tx.checked_sub(t4_client_rx)?;
    let offset = a.checked_add(b)? / 2;
    Some(NtpSample {
        offset_ms: offset,
        rtt_ms: rtt,
    })
}

fn sanitize_field(s: &str, max_len: usize) -> String {
    s.chars()
        .filter(|&c| c != '|' && c != '\n' && c != '\r' && !c.is_control())
        .take(max_len)
        .collect()
}

/// Encode un beacon `GMSH1|` dans un datagramme UDP borné à `MAX_MESH_BEACON_BYTES`.
pub fn encode_mesh_beacon(b: &MeshBeacon) -> Vec<u8> {
    let header = format!(
        "{}|{}|{}|{}|{}\n",
        MESH_BEACON_MAGIC,
        sanitize_field(&b.device_id, 48),
        sanitize_field(&b.name, 48),
        b.http_port,
        b.lamport_clock
    );
    let mut out = header.into_bytes();
    for item in &b.watch_items {
        let line = format!(
            "W|{}|{}|{}\n",
            item.lamport_ts,
            sanitize_field(&item.origin_device, 48),
            sanitize_field(&item.target, 128)
        );
        if out.len() + line.len() > MAX_MESH_BEACON_BYTES {
            break;
        }
        out.extend_from_slice(line.as_bytes());
    }
    out
}

/// Décode un beacon UDP `GMSH1|`, rejette tout paquet surdimensionné ou malformé.
pub fn decode_mesh_beacon(raw: &[u8]) -> Option<MeshBeacon> {
    if raw.is_empty() || raw.len() > MAX_MESH_BEACON_BYTES {
        return None;
    }
    let text = core::str::from_utf8(raw).ok()?;
    let mut lines = text.lines();
    let header = lines.next()?;
    let mut hp = header.split('|');
    if hp.next()? != MESH_BEACON_MAGIC {
        return None;
    }
    let device_id = hp.next()?.trim();
    let name = hp.next()?.trim();
    let http_port = hp.next()?.parse::<u16>().ok()?;
    let lamport_clock = hp.next()?.parse::<u64>().ok()?;
    if device_id.is_empty() || hp.next().is_some() {
        return None;
    }
    let mut watch_items = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let mut wp = line.split('|');
        if wp.next()? != "W" {
            return None;
        }
        let lamport_ts = wp.next()?.parse::<u64>().ok()?;
        let origin_device = wp.next()?.to_string();
        let target = wp.next()?.to_string();
        if target.is_empty() || origin_device.is_empty() || wp.next().is_some() {
            return None;
        }
        watch_items.push(ReplicatedWatchItem {
            target,
            lamport_ts,
            origin_device,
        });
    }
    Some(MeshBeacon {
        device_id: device_id.to_string(),
        name: name.to_string(),
        http_port,
        lamport_clock,
        watch_items,
    })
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

#[derive(Clone, Debug)]
struct TrackedPeer {
    peer: MeshPeer,
    last_seen_ms: u64,
}

/// Nœud de synchronisation LAN Multi-TV (CRDT Lamport + TTL pairs).
#[derive(Clone, Debug)]
pub struct GaiaMeshNode {
    device_id: String,
    name: String,
    http_port: u16,
    lamport_clock: u64,
    watch_items: Vec<ReplicatedWatchItem>,
    tracked_peers: Vec<TrackedPeer>,
    public_peers: Vec<MeshPeer>,
}

impl GaiaMeshNode {
    pub fn new(device_id: impl Into<String>, name: impl Into<String>, http_port: u16) -> Self {
        Self {
            device_id: device_id.into(),
            name: name.into(),
            http_port,
            lamport_clock: 0,
            watch_items: Vec::new(),
            tracked_peers: Vec::new(),
            public_peers: Vec::new(),
        }
    }

    pub fn record_local_watch(&mut self, target: &str) {
        self.lamport_clock = self.lamport_clock.saturating_add(1);
        let item = ReplicatedWatchItem {
            target: target.to_string(),
            lamport_ts: self.lamport_clock,
            origin_device: self.device_id.clone(),
        };
        self.watch_items = merge_watch_items(&self.watch_items, &[item]);
    }

    pub fn build_beacon(&self) -> Vec<u8> {
        encode_mesh_beacon(&MeshBeacon {
            device_id: self.device_id.clone(),
            name: self.name.clone(),
            http_port: self.http_port,
            lamport_clock: self.lamport_clock,
            watch_items: self.watch_items.clone(),
        })
    }

    pub fn ingest_beacon(
        &mut self,
        raw: &[u8],
        peer_ip: &str,
        now_ms: u64,
    ) -> Result<usize, &'static str> {
        if !is_safe_lan_peer_ip(peer_ip) {
            return Err("non_lan_peer");
        }
        let beacon = decode_mesh_beacon(raw).ok_or("invalid_beacon")?;
        if beacon.device_id == self.device_id {
            return Ok(self.watch_items.len());
        }
        if let Some(tp) = self
            .tracked_peers
            .iter_mut()
            .find(|p| p.peer.device_id == beacon.device_id)
        {
            tp.peer.name = beacon.name;
            tp.peer.ip = peer_ip.to_string();
            tp.peer.port = beacon.http_port;
            tp.last_seen_ms = now_ms;
        } else if self.tracked_peers.len() < MAX_MESH_PEERS {
            self.tracked_peers.push(TrackedPeer {
                peer: MeshPeer {
                    device_id: beacon.device_id,
                    name: beacon.name,
                    ip: peer_ip.to_string(),
                    port: beacon.http_port,
                    clock_offset_ms: 0,
                },
                last_seen_ms: now_ms,
            });
        }
        self.sync_public_peers();
        self.watch_items = merge_watch_items(&self.watch_items, &beacon.watch_items);
        self.lamport_clock = self.lamport_clock.max(beacon.lamport_clock).saturating_add(1);
        Ok(self.watch_items.len())
    }

    pub fn prune_stale_peers(&mut self, now_ms: u64, ttl_ms: u64) -> usize {
        let before = self.tracked_peers.len();
        self.tracked_peers
            .retain(|tp| now_ms.saturating_sub(tp.last_seen_ms) <= ttl_ms);
        let removed = before - self.tracked_peers.len();
        if removed > 0 {
            self.sync_public_peers();
        }
        removed
    }

    fn sync_public_peers(&mut self) {
        self.public_peers = self.tracked_peers.iter().map(|tp| tp.peer.clone()).collect();
    }

    pub fn peers(&self) -> &[MeshPeer] {
        &self.public_peers
    }

    pub fn watch_items(&self) -> &[ReplicatedWatchItem] {
        &self.watch_items
    }

    pub fn lamport_clock(&self) -> u64 {
        self.lamport_clock
    }

    pub fn status_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"device_id\":\"{}\",\"peers\":{},\"watch_items\":{},\"lamport_clock\":{}}}",
            self.device_id.replace('"', ""),
            self.tracked_peers.len(),
            self.watch_items.len(),
            self.lamport_clock
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;
    use std::time::Duration;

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

    #[test]
    fn ntp_4_timestamp_estimator_computes_offset_and_rejects_high_rtt() {
        // Serveur en avance de +10 ms, RTT = 8 ms
        let s = estimate_ntp_offset_ms(1000, 1014, 1015, 1009).expect("valid sample");
        assert_eq!(s.rtt_ms, 8);
        assert_eq!(s.offset_ms, 10);
        // RTT trop grand (> 250 ms) ou négatif rejetés
        assert!(estimate_ntp_offset_ms(1000, 1010, 1011, 1400).is_none());
        assert!(estimate_ntp_offset_ms(1000, 1000, 1050, 1010).is_none());
    }

    #[test]
    fn two_mesh_nodes_converge_over_udp_loopback_and_prune_stale_peers() {
        let mut n1 = GaiaMeshNode::new("tv-salon", "Salon", 8080);
        let mut n2 = GaiaMeshNode::new("tv-chambre", "Chambre", 8080);
        n1.record_local_watch("wad:freedoom1.wad");
        n2.record_local_watch("app:netflix");
        n2.record_local_watch("app:smarttube");

        let s1 = UdpSocket::bind("127.0.0.1:0").expect("s1 bind");
        let s2 = UdpSocket::bind("127.0.0.1:0").expect("s2 bind");
        s1.set_read_timeout(Some(Duration::from_secs(2))).expect("s1 timeout");
        s2.set_read_timeout(Some(Duration::from_secs(2))).expect("s2 timeout");
        let a1 = s1.local_addr().expect("a1");
        let a2 = s2.local_addr().expect("a2");

        let b1 = n1.build_beacon();
        let b2 = n2.build_beacon();
        s1.send_to(&b1, a2).expect("send 1->2");
        s2.send_to(&b2, a1).expect("send 2->1");

        let mut buf = [0u8; MAX_MESH_BEACON_BYTES];
        let (len1, src1) = s1.recv_from(&mut buf).expect("recv s1");
        n1.ingest_beacon(&buf[..len1], &src1.ip().to_string(), 1_000)
            .expect("ingest n1");
        let (len2, src2) = s2.recv_from(&mut buf).expect("recv s2");
        n2.ingest_beacon(&buf[..len2], &src2.ip().to_string(), 1_000)
            .expect("ingest n2");

        assert_eq!(n1.watch_items(), n2.watch_items());
        assert_eq!(n1.watch_items().len(), 3);
        assert_eq!(n1.peers().len(), 1);
        assert_eq!(n1.peers()[0].device_id, "tv-chambre");
        assert!(n1.status_json().contains("\"peers\":1"));

        // Garde anti-IP publique
        assert!(n1.ingest_beacon(&b2, "8.8.8.8", 2_000).is_err());

        // Expiration TTL
        assert_eq!(n1.prune_stale_peers(10_000, 5_000), 1);
        assert!(n1.peers().is_empty());
    }
}
