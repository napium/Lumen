#![windows_subsystem = "windows"]

#[path = "../daemon.rs"]
mod daemon;

fn main() {
    if let Err(e) = daemon::run(None) {
        eprintln!("[-] Daemon-Fehler: {e}");
    }
}
