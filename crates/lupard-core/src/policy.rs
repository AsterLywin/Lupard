use std::path::PathBuf;

/// Stable identity of a controlled application.
///
/// On Windows this is the normalized executable path. A display name or a
/// bare executable file name is never used as identity, because portable and
/// installed copies can share a name while remaining different programs.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AppId {
    pub executable_path: PathBuf,
}

impl AppId {
    pub fn new(executable_path: impl Into<PathBuf>) -> Self {
        Self {
            executable_path: executable_path.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Download,
    Upload,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessMode {
    Allow,
    Block,
    Ask,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuotaPeriod {
    Day,
    Week,
    Month,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuotaAction {
    Warn,
    Throttle { bytes_per_second: u64 },
    Block,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuotaRule {
    pub limit_bytes: u64,
    pub period: QuotaPeriod,
    pub count_download: bool,
    pub count_upload: bool,
    pub action: QuotaAction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppRule {
    pub app: AppId,
    pub access: AccessMode,
    pub download_limit_bps: Option<u64>,
    pub upload_limit_bps: Option<u64>,
    pub quota: Option<QuotaRule>,
}

impl AppRule {
    pub fn allowed(app: AppId) -> Self {
        Self {
            app,
            access: AccessMode::Allow,
            download_limit_bps: None,
            upload_limit_bps: None,
            quota: None,
        }
    }

    pub fn speed_limit_bps(&self, direction: Direction) -> Option<u64> {
        match direction {
            Direction::Download => self.download_limit_bps,
            Direction::Upload => self.upload_limit_bps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_and_upload_limits_are_independent() {
        let mut rule = AppRule::allowed(AppId::new(r"C:\Apps\Example.exe"));
        rule.download_limit_bps = Some(1_000_000);
        rule.upload_limit_bps = Some(100_000);

        assert_eq!(rule.speed_limit_bps(Direction::Download), Some(1_000_000));
        assert_eq!(rule.speed_limit_bps(Direction::Upload), Some(100_000));
    }
}
