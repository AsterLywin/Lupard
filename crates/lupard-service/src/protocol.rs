use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Allow,
    Block,
    Ask,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RuleDto {
    pub executable_path: String,
    pub access: Access,
    pub download_limit_bps: Option<u64>,
    pub upload_limit_bps: Option<u64>,
    pub quota_bytes: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    Ping,
    SetRule { rule: RuleDto },
    RemoveRule { executable_path: String },
    ListRules,
    Stats,
    EmergencyStop,
    VpnStatus,
    PendingAsk,
    SetProfile { name: String },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppStatsDto {
    pub executable_path: String,
    pub process_id: u32,
    pub tcp_connections: u32,
    pub udp_endpoints: u32,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub usage_today_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Response {
    Pong { version: String },
    Ok,
    Rules { rules: Vec<RuleDto> },
    Stats { apps: Vec<AppStatsDto> },
    Error { message: String },
    Vpn { mode: String, name: String },
    Pending { apps: Vec<String> },
}

pub fn normalize_path(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trip() {
        let request = Request::SetRule {
            rule: RuleDto {
                executable_path: r"C:\Apps\Example.exe".into(),
                access: Access::Block,
                download_limit_bps: Some(1_000_000),
                upload_limit_bps: None,
                quota_bytes: None,
            },
        };
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
    }

    #[test]
    fn path_identity_is_case_insensitive() {
        assert_eq!(normalize_path(r"C:/Apps/Example.EXE"), r"c:\apps\example.exe");
    }
}
