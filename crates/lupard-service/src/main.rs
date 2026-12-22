fn main() {
    // The Windows service host, WFP integration, WinDivert shaping, and the
    // ACL-protected named-pipe IPC are added in the engine phase. This entry
    // point exists so the workspace shape and service boundary are explicit
    // from the first commit.
    println!("Lupard service {}", env!("CARGO_PKG_VERSION"));
}
