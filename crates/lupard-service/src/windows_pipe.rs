use crate::engine::Engine;
use crate::protocol::{Request, Response};
use crate::windows_engine::{collect_stats, WfpFirewall};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{
    ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn run() -> Result<(), String> {
    let firewall = WfpFirewall::open()?;
    let mut engine = Engine::new(firewall);
    engine.restore(crate::storage::load_rules());
    crate::windows_windivert::shaper().lock().unwrap().seed_usage(&crate::storage::load_usage());
    crate::windows_windivert::sync_limits(&engine.rules());
    crate::windows_windivert::start();
    let pipe_name = wide(r"\\.\pipe\LupardService");

    // SYSTEM and Administrators: full. Interactive users: read/write.
    // No remote clients and no anonymous access.
    let sddl = wide("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)");
    let mut descriptor: *mut c_void = null_mut();
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    };
    if converted == 0 {
        return Err("failed to build pipe security descriptor".into());
    }

    loop {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let pipe: HANDLE = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                &attributes,
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            unsafe { LocalFree(descriptor); }
            return Err("CreateNamedPipeW failed".into());
        }

        unsafe { ConnectNamedPipe(pipe, null_mut()); }

        let mut buffer = vec![0u8; 65536];
        let mut read = 0u32;
        let ok = unsafe {
            ReadFile(
                pipe,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut read,
                null_mut(),
            )
        };
        if ok != 0 && read > 0 {
            {
                unsafe {
                    #[repr(C)]
                    struct SystemTime { year: u16, month: u16, day_of_week: u16, day: u16,
                                        hour: u16, minute: u16, second: u16, millis: u16 }
                    extern "system" { fn GetLocalTime(time: *mut SystemTime); }
                    let mut now: SystemTime = std::mem::zeroed();
                    GetLocalTime(&mut now);
                    engine.apply_schedule(now.hour * 60 + now.minute, now.day_of_week as u8);
                }
                let rates = crate::windows_windivert::shaper().lock().unwrap().take_rates();
                let totals: std::collections::HashMap<String, u64> =
                    rates.iter().map(|(k, v)| (k.clone(), v.2)).collect();
                engine.enforce_quota(&totals);
                crate::storage::save_usage(&totals);
                let mut stats = collect_stats();
                for app in stats.iter_mut() {
                    if let Some((down, up, total)) = rates.get(&crate::protocol::normalize_path(&app.executable_path)) {
                        app.download_bps = *down;
                        app.upload_bps = *up;
                        app.usage_today_bytes = *total;
                    }
                }
                engine.set_stats(stats);
            }
            let response = match serde_json::from_slice::<Request>(&buffer[..read as usize]) {
                Ok(Request::VpnStatus) => {
                    let status = crate::windows_engine::vpn_status();
                    let mode = match status.mode {
                        crate::vpn::VpnMode::None => "none",
                        crate::vpn::VpnMode::Tun => "tun",
                        crate::vpn::VpnMode::ProxyClient => "proxy",
                        crate::vpn::VpnMode::Mesh => "mesh",
                    };
                    Response::Vpn { mode: mode.into(), name: status.name }
                }
                Ok(request) => {
                    let response = engine.handle(request);
                    crate::windows_windivert::sync_limits(&engine.rules());
                    crate::storage::save_rules(&engine.rules());
                    response
                }
                Err(error) => Response::Error { message: error.to_string() },
            };
            if let Ok(mut payload) = serde_json::to_vec(&response) {
                payload.push(b'\n');
                let mut written = 0u32;
                unsafe {
                    WriteFile(
                        pipe,
                        payload.as_ptr(),
                        payload.len() as u32,
                        &mut written,
                        null_mut(),
                    );
                }
            }
        }

        unsafe {
            DisconnectNamedPipe(pipe);
            CloseHandle(pipe);
        }
    }
}


/// --install / --uninstall: register the background service with recovery.
pub fn service_command(args: &[String]) -> i32 {
    let exe = match std::env::current_exe() { Ok(p) => p, Err(_) => return 1 };
    let run = |cmd: &str, cmd_args: &[&str]| {
        std::process::Command::new(cmd).args(cmd_args).status().map(|s| s.success()).unwrap_or(false)
    };
    if args.iter().any(|a| a == "--uninstall") {
        run("sc.exe", &["stop", "LupardService"]);
        return if run("sc.exe", &["delete", "LupardService"]) { 0 } else { 1 };
    }
    let bin = format!("\"{}\"", exe.display());
    let created = run("sc.exe", &["create", "LupardService", "binPath=", &bin, "start=", "auto", "DisplayName=", "Lupard Service"]);
    if !created { return 1; }
    run("sc.exe", &["description", "LupardService", "Lupard per-app internet control"]);
    run("sc.exe", &["failure", "LupardService", "reset=", "86400", "actions=", "restart/5000/restart/5000/restart/30000"]);
    if run("sc.exe", &["start", "LupardService"]) { 0 } else { 1 }
}
