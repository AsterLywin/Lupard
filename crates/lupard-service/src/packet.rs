//! Minimal, allocation-light IP packet header parsing for attribution.
//! Only the fields Lupard needs are read; payload is never inspected.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction { Download, Upload }

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FlowKey {
    pub protocol: u8,
    pub local_ip: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacketInfo {
    pub protocol: u8,
    pub src_ip: String,
    pub src_port: u16,
    pub dst_ip: String,
    pub dst_port: u16,
    pub bytes: usize,
}

fn ports(packet: &[u8], offset: usize, protocol: u8) -> Option<(u16, u16)> {
    if protocol != 6 && protocol != 17 { return Some((0, 0)); }
    if packet.len() < offset + 4 { return None; }
    Some((u16::from_be_bytes([packet[offset], packet[offset+1]]),
          u16::from_be_bytes([packet[offset+2], packet[offset+3]])))
}

pub fn parse(packet: &[u8]) -> Option<PacketInfo> {
    if packet.is_empty() { return None; }
    match packet[0] >> 4 {
        4 => {
            if packet.len() < 20 { return None; }
            let ihl = ((packet[0] & 0x0f) as usize) * 4;
            if ihl < 20 || packet.len() < ihl { return None; }
            let protocol = packet[9];
            let (src_port, dst_port) = ports(packet, ihl, protocol)?;
            Some(PacketInfo { protocol,
                src_ip: format!("{}.{}.{}.{}", packet[12], packet[13], packet[14], packet[15]), src_port,
                dst_ip: format!("{}.{}.{}.{}", packet[16], packet[17], packet[18], packet[19]), dst_port,
                bytes: packet.len() })
        }
        6 => {
            if packet.len() < 40 { return None; }
            let mut protocol = packet[6];
            let mut offset = 40usize;
            // Walk common extension headers.
            loop {
                match protocol {
                    0 | 43 | 60 => {
                        if packet.len() < offset + 2 { return None; }
                        let next = packet[offset];
                        offset += ((packet[offset+1] as usize) + 1) * 8;
                        protocol = next;
                    }
                    44 => {
                        if packet.len() < offset + 8 { return None; }
                        let next = packet[offset];
                        offset += 8;
                        protocol = next;
                    }
                    _ => break,
                }
                if offset > packet.len() { return None; }
            }
            let fmt = |b: &[u8]| {
                let mut parts = Vec::new();
                for i in (0..16).step_by(2) { parts.push(format!("{:x}", u16::from_be_bytes([b[i], b[i+1]]))); }
                parts.join(":")
            };
            let (src_port, dst_port) = ports(packet, offset, protocol)?;
            Some(PacketInfo { protocol, src_ip: fmt(&packet[8..24]), src_port,
                dst_ip: fmt(&packet[24..40]), dst_port, bytes: packet.len() })
        }
        _ => None,
    }
}

impl PacketInfo {
    /// Flow key from the local application's point of view.
    pub fn flow_key(&self, direction: Direction) -> FlowKey {
        match direction {
            Direction::Upload => FlowKey { protocol: self.protocol, local_ip: self.src_ip.clone(), local_port: self.src_port, remote_ip: self.dst_ip.clone(), remote_port: self.dst_port },
            Direction::Download => FlowKey { protocol: self.protocol, local_ip: self.dst_ip.clone(), local_port: self.dst_port, remote_ip: self.src_ip.clone(), remote_port: self.src_port },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_ipv4_tcp() {
        let mut p = vec![0u8; 40];
        p[0] = 0x45; p[9] = 6;
        p[12..16].copy_from_slice(&[192,168,1,2]);
        p[16..20].copy_from_slice(&[8,8,8,8]);
        p[20..22].copy_from_slice(&5000u16.to_be_bytes());
        p[22..24].copy_from_slice(&443u16.to_be_bytes());
        let info = parse(&p).unwrap();
        assert_eq!(info.src_ip, "192.168.1.2");
        assert_eq!(info.dst_port, 443);
        assert_eq!(info.flow_key(Direction::Upload).local_port, 5000);
    }
    #[test]
    fn rejects_garbage() { assert!(parse(&[0xff, 1, 2]).is_none()); assert!(parse(&[]).is_none()); }
}
