#[cfg(windows)]
fn main() {
    match motion_tray::Host::hosted_processes() {
        Some(pids) => println!(
            "{}",
            serde_json::json!({"hub": true, "hosted_processes": pids})
        ),
        None => {
            println!("{}", serde_json::json!({"hub": false}));
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Motion suite tray diagnostics are available on Windows.");
}
