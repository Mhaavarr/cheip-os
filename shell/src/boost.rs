//! Input boost: the CPU straight to its top speed on a touch or a key, and
//! back to the screen-on floor 1.5 s after the last one (as Android's input
//! boost). The clocks otherwise ramp up during an app's opening animation:
//! measured on the realme XT, skipped frames while opening an app 4-8 with
//! the floor alone, 0-1 with the CPU at its top.
//!
//! Only where the shell may write the cores' scaling_min_freq (the realme
//! package gives group video that right); the floor to go back to is the one
//! cheip-helper "ui on|off" last set, in /run/cheip-floor-<policy>.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

static BOOSTED: AtomicBool = AtomicBool::new(false);
static LAST_MS: AtomicU64 = AtomicU64::new(0);
static WORKER: OnceLock<std::thread::Thread> = OnceLock::new();
const HOLD_MS: u64 = 1500;

/// Starts the boost thread if the cores' minimum speed can be written
#[cfg(feature = "native")]
pub fn start() {
    let dir = std::path::Path::new("/sys/devices/system/cpu/cpufreq");
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut pols: Vec<std::path::PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("policy")).unwrap_or(false))
        .collect();
    pols.sort();
    let writable = |p: &std::path::Path| std::fs::OpenOptions::new().write(true).open(p.join("scaling_min_freq")).is_ok();
    if pols.is_empty() || !pols.iter().all(|p| writable(p)) {
        return;
    }
    if let Ok(h) = std::thread::Builder::new().name("input-boost".into()).spawn(move || worker(pols)) {
        let _ = WORKER.set(h.thread().clone());
    }
}

#[cfg(not(feature = "native"))]
pub fn start() {}

/// A touch or a key: boost now (cheap: called for every input event)
pub fn kick() {
    LAST_MS.store(crate::keys::mono_ms(), Relaxed);
    if !BOOSTED.load(Relaxed) {
        if let Some(t) = WORKER.get() {
            t.unpark();
        }
    }
}

#[cfg(feature = "native")]
fn worker(pols: Vec<std::path::PathBuf>) {
    use std::fs;
    use std::path::Path;
    let idle_ms = || crate::keys::mono_ms().saturating_sub(LAST_MS.load(Relaxed));
    loop {
        if !BOOSTED.load(Relaxed) {
            std::thread::park();
            // a recent input only (park can wake on its own); not with the
            // screen off or in Battery Saver
            if idle_ms() > HOLD_MS || Path::new("/run/cheip-screen-off").exists() || Path::new("/var/lib/cheip/saver").exists() {
                continue;
            }
            for p in &pols {
                // the top allowed now (the CPU top speed slider can cap it)
                if let Ok(max) = fs::read_to_string(p.join("scaling_max_freq")) {
                    let _ = fs::write(p.join("scaling_min_freq"), max.trim());
                }
            }
            BOOSTED.store(true, Relaxed);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        if idle_ms() > HOLD_MS {
            for p in &pols {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let floor = fs::read_to_string(format!("/run/cheip-floor-{name}")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "300000".to_string());
                let _ = fs::write(p.join("scaling_min_freq"), floor);
            }
            BOOSTED.store(false, Relaxed);
        }
    }
}
