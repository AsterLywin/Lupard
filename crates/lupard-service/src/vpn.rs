//! VPN / proxy detection classification. Pure logic over adapter
//! descriptions and running process names, so it is testable anywhere.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VpnMode { None, Tun, ProxyClient, Mesh }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VpnStatus {
    pub mode: VpnMode,
    pub name: String,
}

const TUN_MARKERS: &[&str] = &[
    "wintun", "tap-windows", "tap adapter", "wireguard", "openvpn",
    "nordlynx", "mullvad", "proton", "expressvpn", "surfshark",
    "cloudflare warp", "wan miniport", "vpn adapter", "tun adapter",
    "sing-box", "hiddify", "nekoray", "clash",
];
const MESH_MARKERS: &[&str] = &["tailscale", "zerotier"];
const CLIENT_PROCESSES: &[&str] = &[
    "nekoray", "nekobox", "hiddify", "v2rayn", "v2rayng", "clash",
    "mihomo", "sing-box", "xray", "wireguard", "openvpn", "warp-svc",
    "tailscale", "zerotier",
];

pub fn classify(adapters: &[String], processes: &[String]) -> VpnStatus {
    let lower_adapters: Vec<String> = adapters.iter().map(|a| a.to_lowercase()).collect();
    for adapter in &lower_adapters {
        if MESH_MARKERS.iter().any(|m| adapter.contains(m)) {
            return VpnStatus { mode: VpnMode::Mesh, name: adapter.clone() };
        }
    }
    for adapter in &lower_adapters {
        if TUN_MARKERS.iter().any(|m| adapter.contains(m)) {
            return VpnStatus { mode: VpnMode::Tun, name: adapter.clone() };
        }
    }
    for process in processes {
        let p = process.to_lowercase();
        if CLIENT_PROCESSES.iter().any(|c| p.contains(c)) {
            let mode = if MESH_MARKERS.iter().any(|m| p.contains(m)) { VpnMode::Mesh } else { VpnMode::ProxyClient };
            return VpnStatus { mode, name: process.clone() };
        }
    }
    VpnStatus { mode: VpnMode::None, name: String::new() }
}

/// A VPN client's own traffic must never be blocked by accident.
pub fn is_vpn_client(path: &str) -> bool {
    let p = path.to_lowercase();
    CLIENT_PROCESSES.iter().any(|c| p.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_wintun() {
        let s = classify(&["Wintun Userspace Tunnel".into()], &[]);
        assert_eq!(s.mode, VpnMode::Tun);
    }
    #[test]
    fn detects_proxy_client_process() {
        let s = classify(&["Realtek PCIe GbE".into()], &[r"C:\Apps\Nekoray\nekoray.exe".into()]);
        assert_eq!(s.mode, VpnMode::ProxyClient);
    }
    #[test]
    fn plain_adapter_is_none() {
        assert_eq!(classify(&["Intel Wi-Fi 6".into()], &[]).mode, VpnMode::None);
    }
}
