//! Unified micro-app launcher (`dabaoski-micro <presence|captouch|info|creds|flows|wire>`).

use dabaoski_microapps::{MicroAppKind, run_standalone_microapp};

fn main() {
    let pick = std::env::args()
        .skip(1)
        .find_map(|arg| match arg.as_str() {
            "presence" | "wink" => Some(MicroAppKind::Presence),
            "captouch" | "cap" | "tuning" => Some(MicroAppKind::Captouch),
            "info" | "ctap" | "vendor" => Some(MicroAppKind::Info),
            "creds" | "pin" | "vault" => Some(MicroAppKind::Creds),
            "flows" | "test" | "tests" => Some(MicroAppKind::Flows),
            "wire" | "postcard" | "packets" => Some(MicroAppKind::Wire),
            "--help" | "-h" => {
                println!(
                    "Usage: dabaoski-micro <presence|captouch|info|creds|flows|wire> [Rune headless flags]"
                );
                std::process::exit(0);
            }
            _ => None,
        })
        .unwrap_or(MicroAppKind::Presence);

    run_standalone_microapp(pick);
}
