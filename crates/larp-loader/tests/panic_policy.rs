//! The panic policy for the title's callbacks (`extern "system"`): a panic
//! there cannot unwind into the title, so Rust aborts the process, but only
//! after the panic hook has run, which is where `larp_loader::log_crashes_to`
//! writes the crash log. This locks that order in a child process.

use std::io::Write;
use std::process::Command;

/// What the child's panic hook writes, and all it writes.
const MARKER: &str = "LARP-PANIC-PROBE";

/// Set on the child only: `panic_probe` does nothing without it.
const PROBE: &str = "LARP_PANIC_PROBE";

#[test]
fn panic_hook_runs_before_nounwind_abort() {
    let out = Command::new(std::env::current_exe().expect("test binary path"))
        .args(["--exact", "panic_probe", "--nocapture"])
        .env(PROBE, "1")
        .output()
        .expect("run the probe");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "the probe exited cleanly ({}): {stderr}",
        out.status
    );
    assert!(
        stderr.contains(MARKER),
        "no panic hook output before the abort ({}): {stderr}",
        out.status
    );
}

/// The child: panics in a callback with the title's ABI.
#[test]
fn panic_probe() {
    if std::env::var_os(PROBE).is_none() {
        return;
    }
    std::panic::set_hook(Box::new(|_| {
        let _ = std::io::stderr().write_all(MARKER.as_bytes());
    }));

    extern "system" fn boom() {
        panic!("probe");
    }
    boom();
}
