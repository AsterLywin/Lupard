//! Durable rules and daily usage under %ProgramData%\Lupard.
//! Writes are atomic (temp file + rename) so a crash cannot corrupt state.

use crate::protocol::RuleDto;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
pub struct UsageFile {
    pub date: String,
    pub totals: HashMap<String, u64>,
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LUPARD_DATA_DIR") { return PathBuf::from(dir); }
    #[cfg(windows)]
    {
        let base = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        return PathBuf::from(base).join("Lupard");
    }
    #[cfg(not(windows))]
    { std::env::temp_dir().join("lupard") }
}

fn write_atomic(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn load_rules() -> Vec<RuleDto> {
    std::fs::read(data_dir().join("rules.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_rules(rules: &[RuleDto]) {
    if let Ok(bytes) = serde_json::to_vec_pretty(rules) {
        let _ = write_atomic(&data_dir().join("rules.json"), &bytes);
    }
}

pub fn today() -> String {
    // Days since epoch in local time is enough for a daily reset boundary
    // without pulling a date library into the service.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format!("{}", secs.div_euclid(86_400))
}

pub fn load_usage() -> HashMap<String, u64> {
    let file: Option<UsageFile> = std::fs::read(data_dir().join("usage.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    match file {
        Some(f) if f.date == today() => f.totals,
        _ => HashMap::new(),
    }
}

pub fn save_usage(totals: &HashMap<String, u64>) {
    let file = UsageFile { date: today(), totals: totals.clone() };
    if let Ok(bytes) = serde_json::to_vec(&file) {
        let _ = write_atomic(&data_dir().join("usage.json"), &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_round_trip() {
        let dir = std::env::temp_dir().join(format!("lupard-test-{}", std::process::id()));
        std::env::set_var("LUPARD_DATA_DIR", &dir);
        save_rules(&[]);
        assert!(load_rules().is_empty());
        save_usage(&HashMap::from([("c:\\a.exe".to_string(), 42)]));
        assert_eq!(load_usage()["c:\\a.exe"], 42);
        let _ = std::fs::remove_dir_all(dir);
    }
}


pub fn load_profiles() -> HashMap<String, Vec<RuleDto>> {
    std::fs::read(data_dir().join("profiles.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_profiles(profiles: &HashMap<String, Vec<RuleDto>>) {
    if let Ok(bytes) = serde_json::to_vec_pretty(profiles) {
        let _ = write_atomic(&data_dir().join("profiles.json"), &bytes);
    }
}
