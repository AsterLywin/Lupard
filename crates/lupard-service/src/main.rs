mod engine;
mod packet;
mod shaper;
mod storage;
mod vpn;
mod protocol;

#[cfg(windows)]
mod windows_engine;
#[cfg(windows)]
mod windows_pipe;
#[cfg(windows)]
mod windows_windivert;

fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--install" || a == "--uninstall") {
            std::process::exit(windows_pipe::service_command(&args));
        }
        if let Err(error) = windows_pipe::run() {
            eprintln!("Lupard service failed: {error}");
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    {
        println!("Lupard service {} (Windows only)", env!("CARGO_PKG_VERSION"));
    }
}
