use crate::protocol::{normalize_path, Access, AppStatsDto, Request, Response, RuleDto};
use std::collections::HashMap;

pub trait Firewall {
    fn apply(&mut self, rules: &[RuleDto]) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
}

pub struct NoopFirewall;
impl Firewall for NoopFirewall {
    fn apply(&mut self, _rules: &[RuleDto]) -> Result<(), String> { Ok(()) }
    fn clear(&mut self) -> Result<(), String> { Ok(()) }
}

pub struct Engine<F: Firewall> {
    firewall: F,
    rules: HashMap<String, RuleDto>,
    stats: Vec<AppStatsDto>,
    profile: String,
}

impl<F: Firewall> Engine<F> {
    pub fn new(firewall: F) -> Self {
        Self { firewall, rules: HashMap::new(), stats: Vec::new(), profile: "normal".into() }
    }

    pub fn set_stats(&mut self, stats: Vec<AppStatsDto>) {
        self.stats = stats;
    }

    pub fn handle(&mut self, request: Request) -> Response {
        match request {
            Request::Ping => Response::Pong { version: env!("CARGO_PKG_VERSION").into() },
            Request::SetRule { rule } => {
                if rule.executable_path.trim().is_empty() {
                    return Response::Error { message: "executable_path is empty".into() };
                }
                let key = normalize_path(&rule.executable_path);
                let previous = self.rules.insert(key.clone(), rule);
                match self.firewall.apply(&self.rule_list()) {
                    Ok(()) => Response::Ok,
                    Err(message) => {
                        match previous {
                            Some(old) => { self.rules.insert(key, old); }
                            None => { self.rules.remove(&key); }
                        }
                        Response::Error { message }
                    }
                }
            }
            Request::RemoveRule { executable_path } => {
                self.rules.remove(&normalize_path(&executable_path));
                match self.firewall.apply(&self.rule_list()) {
                    Ok(()) => Response::Ok,
                    Err(message) => Response::Error { message },
                }
            }
            Request::ListRules => Response::Rules { rules: self.rule_list() },
            Request::Stats => Response::Stats { apps: self.stats.clone() },
            Request::SetProfile { name } => {
                let mut profiles = crate::storage::load_profiles();
                profiles.insert(self.profile.clone(), self.rule_list());
                self.profile = name.clone();
                let rules = profiles.get(&name).cloned().unwrap_or_default();
                crate::storage::save_profiles(&profiles);
                self.rules.clear();
                self.restore(rules);
                Response::Ok
            }
            Request::PendingAsk => Response::Pending {
                apps: self.rule_list().into_iter()
                    .filter(|r| r.access == Access::Ask)
                    .map(|r| r.executable_path).collect(),
            },
            Request::VpnStatus => Response::Vpn { mode: "none".into(), name: String::new() },
            Request::EmergencyStop => {
                self.rules.clear();
                match self.firewall.clear() {
                    Ok(()) => Response::Ok,
                    Err(message) => Response::Error { message },
                }
            }
        }
    }

    fn rule_list(&self) -> Vec<RuleDto> {
        let mut rules: Vec<_> = self.rules.values().cloned().collect();
        rules.sort_by(|a, b| a.executable_path.cmp(&b.executable_path));
        rules
    }

    pub fn rules(&self) -> Vec<RuleDto> { self.rule_list() }

    pub fn restore(&mut self, rules: Vec<RuleDto>) {
        for rule in rules {
            self.rules.insert(normalize_path(&rule.executable_path), rule);
        }
        let _ = self.firewall.apply(&self.rule_list());
    }

    /// Block apps whose counted usage reached their quota.
    pub fn enforce_quota(&mut self, totals: &HashMap<String, u64>) {
        let mut changed = false;
        for (key, rule) in self.rules.iter_mut() {
            if let Some(quota) = rule.quota_bytes {
                if quota > 0 && rule.access != Access::Block
                    && totals.get(key).copied().unwrap_or(0) >= quota {
                    rule.access = Access::Block;
                    changed = true;
                }
            }
        }
        if changed { let _ = self.firewall.apply(&self.rule_list()); }
    }

    /// Re-apply rules for the current time: scheduled rules only bite
    /// inside their window.
    pub fn apply_schedule(&mut self, minute: u16, weekday: u8) {
        let effective: Vec<RuleDto> = self.rule_list().into_iter().map(|mut rule| {
            if !rule.active_at(minute, weekday) { rule.access = Access::Allow; }
            rule
        }).collect();
        let _ = self.firewall.apply(&effective);
    }

    pub fn blocked_rules(&self) -> Vec<RuleDto> {
        self.rule_list().into_iter().filter(|r| r.access == Access::Block).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emergency_stop_clears_rules() {
        let mut engine = Engine::new(NoopFirewall);
        engine.handle(Request::SetRule { rule: RuleDto {
            executable_path: r"C:\Apps\A.exe".into(), access: Access::Block,
            download_limit_bps: None, upload_limit_bps: None, quota_bytes: None, schedule_start: None, schedule_end: None, schedule_days: 0,
        }});
        assert_eq!(engine.blocked_rules().len(), 1);
        engine.handle(Request::EmergencyStop);
        assert!(engine.blocked_rules().is_empty());
    }
}
