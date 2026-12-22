//! WinDivert packet capture, per-app byte counting and speed shaping.
//! The DLL is loaded dynamically from beside the service executable and is
//! shipped as a separate, replaceable LGPL component. If it is missing the
//! service still runs (fail-open): blocking keeps working, shaping does not.

use crate::packet::{parse, Direction};
use crate::protocol::RuleDto;
use crate::shaper::Shaper;
use std::collections::{BinaryHeap, HashMap};
use std::ffi::{c_char, c_void};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type OpenFn = unsafe extern "system" fn(*const c_char, i32, i16, u64) -> HANDLE;
type RecvFn = unsafe extern "system" fn(HANDLE, *mut c_void, u32, *mut u32, *mut c_void) -> i32;
type SendFn = unsafe extern "system" fn(HANDLE, *const c_void, u32, *mut u32, *const c_void) -> i32;

pub fn shaper() -> &'static Mutex<Shaper> {
    static SHAPER: OnceLock<Mutex<Shaper>> = OnceLock::new();
    SHAPER.get_or_init(|| Mutex::new(Shaper::new()))
}

pub fn sync_limits(rules: &[RuleDto]) {
    let mut guard = shaper().lock().unwrap();
    for rule in rules {
        guard.set_limit(&rule.executable_path, Direction::Download, rule.download_limit_bps);
        guard.set_limit(&rule.executable_path, Direction::Upload, rule.upload_limit_bps);
    }
}

struct Queued {
    release: Instant,
    packet: Vec<u8>,
    address: [u8; 80],
}
impl PartialEq for Queued { fn eq(&self, other: &Self) -> bool { self.release == other.release } }
impl Eq for Queued {}
impl PartialOrd for Queued { fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(other)) } }
impl Ord for Queued {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering { other.release.cmp(&self.release) }
}

fn load() -> Option<(OpenFn, RecvFn, SendFn)> {
    unsafe {
        let exe = std::env::current_exe().ok()?;
        let dll = exe.parent()?.join("WinDivert.dll");
        let wide: Vec<u16> = dll.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let module = LoadLibraryW(wide.as_ptr());
        if module.is_null() { return None; }
        let open: OpenFn = std::mem::transmute(GetProcAddress(module, b"WinDivertOpen\0".as_ptr())?);
        let recv: RecvFn = std::mem::transmute(GetProcAddress(module, b"WinDivertRecv\0".as_ptr())?);
        let send: SendFn = std::mem::transmute(GetProcAddress(module, b"WinDivertSend\0".as_ptr())?);
        Some((open, recv, send))
    }
}

/// Start capture on background threads. Returns false when WinDivert is not
/// installed beside the service; the caller keeps running fail-open.
pub fn start() -> bool {
    let Some((open, recv, send)) = load() else { return false };
    let handle = unsafe { open(b"true\0".as_ptr() as *const c_char, 0, 0, 0) };
    if handle.is_null() || handle as isize == -1 { return false; }
    let handle_addr = handle as usize;

    let (tx, rx): (Sender<Queued>, Receiver<Queued>) = channel();
    std::thread::spawn(move || {
        let handle = handle_addr as HANDLE;
        let mut heap: BinaryHeap<Queued> = BinaryHeap::new();
        loop {
            while let Ok(item) = rx.try_recv() { heap.push(item); }
            let now = Instant::now();
            let mut sent_any = false;
            while let Some(top) = heap.peek() {
                if top.release > now { break; }
                let item = heap.pop().unwrap();
                let mut sent = 0u32;
                unsafe { send(handle, item.packet.as_ptr() as *const c_void, item.packet.len() as u32, &mut sent, item.address.as_ptr() as *const c_void); }
                shaper().lock().unwrap().released(item.packet.len());
                sent_any = true;
            }
            if !sent_any { std::thread::sleep(Duration::from_millis(1)); }
        }
    });

    std::thread::spawn(move || {
        let handle = handle_addr as HANDLE;
        let mut owners: HashMap<crate::packet::FlowKey, String> = HashMap::new();
        let mut owners_at = Instant::now() - Duration::from_secs(2);
        let mut buffer = vec![0u8; 65535];
        loop {
            let mut address = [0u8; 80];
            let mut received = 0u32;
            let ok = unsafe { recv(handle, buffer.as_mut_ptr() as *mut c_void, buffer.len() as u32, &mut received, address.as_mut_ptr() as *mut c_void) };
            if ok == 0 || received == 0 { continue; }
            let packet = buffer[..received as usize].to_vec();
            let outbound = address[10] & 0x02 != 0;
            let direction = if outbound { Direction::Upload } else { Direction::Download };

            let owner = parse(&packet).and_then(|info| {
                if owners_at.elapsed() > Duration::from_secs(1) {
                    owners = crate::windows_engine::flow_owners();
                    owners_at = Instant::now();
                }
                let key = info.flow_key(direction);
                owners.get(&key).cloned().or_else(|| {
                    // UDP sockets are keyed by local endpoint only.
                    owners.iter().find(|(k, _)| k.protocol == key.protocol && k.local_port == key.local_port).map(|(_, v)| v.clone())
                })
            });

            let delay = match owner {
                Some(path) => shaper().lock().unwrap().admit(&path, direction, packet.len()),
                None => Some(Duration::ZERO),
            };
            match delay {
                Some(d) if d == Duration::ZERO => {
                    let mut sent = 0u32;
                    unsafe { send(handle, packet.as_ptr() as *const c_void, packet.len() as u32, &mut sent, address.as_ptr() as *const c_void); }
                }
                Some(d) => { let _ = tx.send(Queued { release: Instant::now() + d, packet, address }); }
                None => {} // bounded queue: drop rather than grow memory
            }
        }
    });
    true
}
