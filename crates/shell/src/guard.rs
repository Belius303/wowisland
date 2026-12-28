//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

/// Epoch milliseconds of the last UI-thread heartbeat (0 = watchdog inactive).
static PULSE: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// Update the UI-thread heartbeat timestamp.
pub fn heartbeat() {
    PULSE.store(now_ms(), SeqCst);
}

/// Anti-freeze watchdog: restores the Windows taskbar if the UI thread stops pulsing for > 8s.
pub fn start_pulse() {
    heartbeat();
    smooth_platform::util::thread("pulse-watchdog", || loop {
        std::thread::sleep(Duration::from_secs(2));
        let last = PULSE.load(SeqCst);
        if last > 0 && now_ms().saturating_sub(last) > 8000 && taskbar::hidden() {
            wowisland_wow::log("UI thread freeze detected (>8s), restoring taskbar");
            taskbar::restore();
        }
    });
}

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return taskbar::restore();
        };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\WowIslandShell-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for WowIsland 0.x to end, but not for longer than that. It gives the taskbar back as its last act,
/// which must not happen after this program has taken it.
pub fn first_generation_ended(time: Duration) {
    let since = std::time::Instant::now();
    while since.elapsed() < time {
        let Ok(m) = (unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\DynamicIslandRustSingleton")) }) else { return };
        let _ = unsafe { CloseHandle(m) };
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waits_for_the_first_generation() {
        let (ready, go) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            let m = unsafe { CreateMutexW(None, true, w!("Local\\DynamicIslandRustSingleton")) }.unwrap();
            ready.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(400));
            let _ = unsafe { CloseHandle(m) };
        });
        go.recv().unwrap();
        let since = std::time::Instant::now();
        first_generation_ended(Duration::from_millis(100));
        assert!(since.elapsed() < Duration::from_millis(390), "no longer than it was told to");
        first_generation_ended(Duration::from_secs(10));
        assert!((350..5000).contains(&since.elapsed().as_millis()));
        t.join().unwrap();
        let since = std::time::Instant::now();
        first_generation_ended(Duration::from_secs(10));
        assert!(since.elapsed() < Duration::from_millis(90), "nobody there");
    }
}
