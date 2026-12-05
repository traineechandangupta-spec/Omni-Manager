//! Omni Manager - CPUI module (CPU monitoring UI).
//!
//! Pure-Rust Windows application: lives in the system tray, samples CPU usage
//! every second and shows a per-core dashboard. On non-Windows hosts the
//! binary falls back to a tiny headless sampler used by the unit tests.

#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod sampler;

#[cfg(windows)]
mod gui;

fn main() {
    #[cfg(windows)]
    {
        if let Err(e) = gui::run() {
            eprintln!("omni-manager: fatal: {e}");
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    {
        let mut s = sampler::CpuSampler::new();
        let snap = s.sample(false);
        println!(
            "omni-manager is a Windows tray application; headless sample: total={:.1}% cores={}",
            snap.total,
            snap.cores.len()
        );
    }
}
