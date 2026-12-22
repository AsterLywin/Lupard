use crate::engine::Firewall;
use crate::protocol::{Access, AppStatsDto, RuleDto};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, FWP_E_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

const PROVIDER_KEY: GUID = GUID::from_u128(0x7a6d2c41_9b3e_4f18_a52d_1c8e6b904d27);
const SUBLAYER_KEY: GUID = GUID::from_u128(0x7a6d2c42_9b3e_4f18_a52d_1c8e6b904d27);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn check(code: u32, operation: &str) -> Result<(), String> {
    if code == 0 { Ok(()) } else { Err(format!("{operation} failed: {code}")) }
}

pub struct WfpFirewall {
    engine: HANDLE,
    filter_ids: Vec<u64>,
}

impl WfpFirewall {
    pub fn open() -> Result<Self, String> {
        unsafe {
            let mut name = wide("Lupard");
            let mut session: FWPM_SESSION0 = zeroed();
            session.displayData.name = name.as_mut_ptr();
            session.flags = FWPM_SESSION_FLAG_DYNAMIC;
            let mut engine: HANDLE = null_mut();
            check(
                FwpmEngineOpen0(null(), RPC_C_AUTHN_WINNT, null(), &session, &mut engine),
                "FwpmEngineOpen0",
            )?;

            let mut provider: FWPM_PROVIDER0 = zeroed();
            provider.providerKey = PROVIDER_KEY;
            provider.displayData.name = name.as_mut_ptr();
            let code = FwpmProviderAdd0(engine, &provider, null_mut());
            if code != 0 && code != FWP_E_ALREADY_EXISTS as u32 {
                FwpmEngineClose0(engine);
                return Err(format!("FwpmProviderAdd0 failed: {code}"));
            }

            let mut sublayer: FWPM_SUBLAYER0 = zeroed();
            sublayer.subLayerKey = SUBLAYER_KEY;
            sublayer.displayData.name = name.as_mut_ptr();
            sublayer.providerKey = &PROVIDER_KEY as *const GUID as *mut GUID;
            sublayer.weight = 0x8000;
            let code = FwpmSubLayerAdd0(engine, &sublayer, null_mut());
            if code != 0 && code != FWP_E_ALREADY_EXISTS as u32 {
                FwpmEngineClose0(engine);
                return Err(format!("FwpmSubLayerAdd0 failed: {code}"));
            }

            Ok(Self { engine, filter_ids: Vec::new() })
        }
    }

    fn delete_filters(&mut self) {
        unsafe {
            for id in self.filter_ids.drain(..) {
                FwpmFilterDeleteById0(self.engine, id);
            }
        }
    }

    fn add_block_filter(&mut self, path: &str, layer: GUID) -> Result<(), String> {
        unsafe {
            let path_wide = wide(path);
            let mut app_id: *mut FWP_BYTE_BLOB = null_mut();
            check(
                FwpmGetAppIdFromFileName0(path_wide.as_ptr(), &mut app_id),
                "FwpmGetAppIdFromFileName0",
            )?;

            let mut name = wide("Lupard block");
            let mut condition: FWPM_FILTER_CONDITION0 = zeroed();
            condition.fieldKey = FWPM_CONDITION_ALE_APP_ID;
            condition.matchType = FWP_MATCH_EQUAL;
            condition.conditionValue.r#type = FWP_BYTE_BLOB_TYPE;
            condition.conditionValue.Anonymous.byteBlob = app_id;

            let mut filter: FWPM_FILTER0 = zeroed();
            filter.displayData.name = name.as_mut_ptr();
            filter.providerKey = &PROVIDER_KEY as *const GUID as *mut GUID;
            filter.layerKey = layer;
            filter.subLayerKey = SUBLAYER_KEY;
            filter.numFilterConditions = 1;
            filter.filterCondition = &mut condition;
            filter.action.r#type = FWP_ACTION_BLOCK;

            let mut id = 0u64;
            let code = FwpmFilterAdd0(self.engine, &filter, null_mut(), &mut id);
            FwpmFreeMemory0(&mut app_id as *mut _ as *mut *mut c_void);
            check(code, "FwpmFilterAdd0")?;
            self.filter_ids.push(id);
            Ok(())
        }
    }
}

impl Firewall for WfpFirewall {
    fn apply(&mut self, rules: &[RuleDto]) -> Result<(), String> {
        self.delete_filters();
        let layers = [
            FWPM_LAYER_ALE_AUTH_CONNECT_V4,
            FWPM_LAYER_ALE_AUTH_CONNECT_V6,
            FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
            FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
        ];
        for rule in rules.iter().filter(|rule| rule.access != Access::Allow) {
            for layer in layers {
                self.add_block_filter(&rule.executable_path, layer)?;
            }
        }
        Ok(())
    }

    fn clear(&mut self) -> Result<(), String> {
        self.delete_filters();
        Ok(())
    }
}

impl Drop for WfpFirewall {
    fn drop(&mut self) {
        unsafe { FwpmEngineClose0(self.engine); }
    }
}

fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buffer = vec![0u16; 32768];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        );
        CloseHandle(handle);
        if ok == 0 {
            None
        } else {
            Some(String::from_utf16_lossy(&buffer[..length as usize]))
        }
    }
}

pub fn collect_stats() -> Vec<AppStatsDto> {
    let mut by_pid: HashMap<u32, AppStatsDto> = HashMap::new();

    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(null_mut(), &mut size, 0, 2, TCP_TABLE_OWNER_PID_ALL, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedTcpTable(
                buffer.as_mut_ptr() as *mut c_void,
                &mut size,
                0,
                2,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            ) == 0
            {
                let table = &*(buffer.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(
                    table.table.as_ptr() as *const MIB_TCPROW_OWNER_PID,
                    table.dwNumEntries as usize,
                );
                for row in rows {
                    let entry = by_pid.entry(row.dwOwningPid).or_insert_with(|| AppStatsDto {
                        process_id: row.dwOwningPid,
                        ..Default::default()
                    });
                    entry.tcp_connections += 1;
                }
            }
        }

        let mut size = 0u32;
        GetExtendedUdpTable(null_mut(), &mut size, 0, 2, UDP_TABLE_OWNER_PID, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedUdpTable(
                buffer.as_mut_ptr() as *mut c_void,
                &mut size,
                0,
                2,
                UDP_TABLE_OWNER_PID,
                0,
            ) == 0
            {
                let table = &*(buffer.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(
                    table.table.as_ptr() as *const MIB_UDPROW_OWNER_PID,
                    table.dwNumEntries as usize,
                );
                for row in rows {
                    let entry = by_pid.entry(row.dwOwningPid).or_insert_with(|| AppStatsDto {
                        process_id: row.dwOwningPid,
                        ..Default::default()
                    });
                    entry.udp_endpoints += 1;
                }
            }
        }
    }

    let mut stats: Vec<_> = by_pid
        .into_values()
        .filter_map(|mut item| {
            item.executable_path = process_path(item.process_id)?;
            Some(item)
        })
        .collect();
    stats.sort_by(|a, b| a.executable_path.cmp(&b.executable_path));
    stats
}

fn dotted(addr: u32) -> String {
    let b = addr.to_le_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}
fn net_port(value: u32) -> u16 {
    let b = value.to_le_bytes();
    u16::from_be_bytes([b[0], b[1]])
}

/// Map each live IPv4 flow to its owning executable path. Used to attribute
/// WinDivert packets (which carry no PID) to an application.
pub fn flow_owners() -> HashMap<crate::packet::FlowKey, String> {
    let mut owners = HashMap::new();
    let mut paths: HashMap<u32, Option<String>> = HashMap::new();
    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(null_mut(), &mut size, 0, 2, TCP_TABLE_OWNER_PID_ALL, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedTcpTable(buffer.as_mut_ptr() as *mut c_void, &mut size, 0, 2, TCP_TABLE_OWNER_PID_ALL, 0) == 0 {
                let table = &*(buffer.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(table.table.as_ptr() as *const MIB_TCPROW_OWNER_PID, table.dwNumEntries as usize);
                for row in rows {
                    let path = paths.entry(row.dwOwningPid).or_insert_with(|| process_path(row.dwOwningPid)).clone();
                    if let Some(path) = path {
                        owners.insert(crate::packet::FlowKey {
                            protocol: 6,
                            local_ip: dotted(row.dwLocalAddr), local_port: net_port(row.dwLocalPort),
                            remote_ip: dotted(row.dwRemoteAddr), remote_port: net_port(row.dwRemotePort),
                        }, path);
                    }
                }
            }
        }
        let mut size = 0u32;
        GetExtendedUdpTable(null_mut(), &mut size, 0, 2, UDP_TABLE_OWNER_PID, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedUdpTable(buffer.as_mut_ptr() as *mut c_void, &mut size, 0, 2, UDP_TABLE_OWNER_PID, 0) == 0 {
                let table = &*(buffer.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(table.table.as_ptr() as *const MIB_UDPROW_OWNER_PID, table.dwNumEntries as usize);
                for row in rows {
                    let path = paths.entry(row.dwOwningPid).or_insert_with(|| process_path(row.dwOwningPid)).clone();
                    if let Some(path) = path {
                        owners.insert(crate::packet::FlowKey {
                            protocol: 17,
                            local_ip: dotted(row.dwLocalAddr), local_port: net_port(row.dwLocalPort),
                            remote_ip: String::new(), remote_port: 0,
                        }, path);
                    }
                }
            }
        }
    }
    flow_owners_v6(&mut owners);
    owners
}

pub fn adapter_descriptions() -> Vec<String> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetAdaptersInfo, IP_ADAPTER_INFO};
    let mut descriptions = Vec::new();
    unsafe {
        let mut size = 0u32;
        GetAdaptersInfo(null_mut(), &mut size);
        if size == 0 { return descriptions; }
        let mut buffer = vec![0u8; size as usize];
        if GetAdaptersInfo(buffer.as_mut_ptr() as *mut IP_ADAPTER_INFO, &mut size) != 0 {
            return descriptions;
        }
        let mut current = buffer.as_ptr() as *const IP_ADAPTER_INFO;
        while !current.is_null() {
            let info = &*current;
            let bytes: Vec<u8> = info.Description.iter().map(|c| *c as u8).take_while(|c| *c != 0).collect();
            descriptions.push(String::from_utf8_lossy(&bytes).into_owned());
            current = info.Next;
        }
    }
    descriptions
}

pub fn vpn_status() -> crate::vpn::VpnStatus {
    let processes: Vec<String> = collect_stats().into_iter().map(|a| a.executable_path).collect();
    crate::vpn::classify(&adapter_descriptions(), &processes)
}


fn ipv6_text(bytes: &[u8; 16]) -> String {
    let mut parts = Vec::new();
    for i in (0..16).step_by(2) {
        parts.push(format!("{:x}", u16::from_be_bytes([bytes[i], bytes[i + 1]])));
    }
    parts.join(":")
}

/// IPv6 flows merged into the same owner map as IPv4.
pub fn flow_owners_v6(owners: &mut HashMap<crate::packet::FlowKey, String>) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID,
        MIB_UDP6TABLE_OWNER_PID,
    };
    let mut paths: HashMap<u32, Option<String>> = HashMap::new();
    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(null_mut(), &mut size, 0, 23, TCP_TABLE_OWNER_PID_ALL, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedTcpTable(buffer.as_mut_ptr() as *mut c_void, &mut size, 0, 23, TCP_TABLE_OWNER_PID_ALL, 0) == 0 {
                let table = &*(buffer.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(table.table.as_ptr() as *const MIB_TCP6ROW_OWNER_PID, table.dwNumEntries as usize);
                for row in rows {
                    let path = paths.entry(row.dwOwningPid).or_insert_with(|| process_path(row.dwOwningPid)).clone();
                    if let Some(path) = path {
                        owners.insert(crate::packet::FlowKey {
                            protocol: 6,
                            local_ip: ipv6_text(&row.ucLocalAddr), local_port: net_port(row.dwLocalPort),
                            remote_ip: ipv6_text(&row.ucRemoteAddr), remote_port: net_port(row.dwRemotePort),
                        }, path);
                    }
                }
            }
        }
        let mut size = 0u32;
        GetExtendedUdpTable(null_mut(), &mut size, 0, 23, UDP_TABLE_OWNER_PID, 0);
        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            if GetExtendedUdpTable(buffer.as_mut_ptr() as *mut c_void, &mut size, 0, 23, UDP_TABLE_OWNER_PID, 0) == 0 {
                let table = &*(buffer.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID);
                let rows = std::slice::from_raw_parts(table.table.as_ptr() as *const MIB_UDP6ROW_OWNER_PID, table.dwNumEntries as usize);
                for row in rows {
                    let path = paths.entry(row.dwOwningPid).or_insert_with(|| process_path(row.dwOwningPid)).clone();
                    if let Some(path) = path {
                        owners.insert(crate::packet::FlowKey {
                            protocol: 17,
                            local_ip: ipv6_text(&row.ucLocalAddr), local_port: net_port(row.dwLocalPort),
                            remote_ip: String::new(), remote_port: 0,
                        }, path);
                    }
                }
            }
        }
    }
}
