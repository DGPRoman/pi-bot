//! System commands: work on any Linux box, read from /proc and /sys.
use std::fs;
use std::path::Path;

pub const HELP: &str = "\
System:
/status - uptime, load, memory, disk, temperature";

pub fn handles(cmd: &str) -> bool {
    cmd == "/status"
}

pub fn status() -> String {
    let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let mut out = format!("🖥 {}", host.trim());
    if let Some(up) = read("/proc/uptime").and_then(|s| uptime(&s)) {
        out.push_str(&format!("\n⏱ up {up}"));
    }
    if let Some(l) = read("/proc/loadavg") {
        let l: Vec<&str> = l.split_whitespace().take(3).collect();
        out.push_str(&format!("\n⚙ load {}", l.join(" ")));
    }
    if let Some(m) = read("/proc/meminfo").and_then(|s| memory(&s)) {
        out.push_str(&format!("\n🧠 {m}"));
    }
    if let Some(d) = disk("/") {
        out.push_str(&format!("\n💾 {d}"));
    }
    if let Some(t) = temperature(Path::new("/sys/class/thermal")) {
        out.push_str(&format!("\n🌡 {t:.1} °C"));
    }
    out
}

fn read(p: &str) -> Option<String> {
    fs::read_to_string(p).ok()
}

fn uptime(s: &str) -> Option<String> {
    let secs = s.split_whitespace().next()?.parse::<f64>().ok()? as u64;
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    Some(if d > 0 {
        format!("{d}d {h}h {m}m")
    } else {
        format!("{h}h {m}m")
    })
}

fn memory(s: &str) -> Option<String> {
    let kb = |key: &str| -> Option<u64> {
        s.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    let (total, avail) = (kb("MemTotal:")?, kb("MemAvailable:")?);
    Some(format!(
        "RAM {} / {} MB used",
        (total - avail) / 1024,
        total / 1024
    ))
}

fn disk(path: &str) -> Option<String> {
    let st = nix_statvfs(path)?;
    let used = st.0.saturating_sub(st.1);
    Some(format!("disk {:.1} / {:.1} GB used", gb(used), gb(st.0)))
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / 1e9
}

/// (total bytes, available bytes) of the filesystem at `path`.
#[allow(clippy::unnecessary_cast)] // the field types are 32-bit on armv7
fn nix_statvfs(path: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(path).ok()?;
    let mut st = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: valid NUL-terminated path and a properly sized out buffer.
    if unsafe { libc::statvfs(c.as_ptr(), st.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so it filled the struct.
    let st = unsafe { st.assume_init() };
    let f = st.f_frsize as u64;
    Some((st.f_blocks as u64 * f, st.f_bavail as u64 * f))
}

/// Highest temperature among thermal zones, in °C (the SoC on a Pi).
fn temperature(dir: &Path) -> Option<f64> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| fs::read_to_string(e.path().join("temp")).ok())
        .filter_map(|t| t.trim().parse::<f64>().ok())
        .map(|m| m / 1000.0)
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc() {
        assert_eq!(uptime("93784.5 100.0").as_deref(), Some("1d 2h 3m"));
        assert_eq!(uptime("3700.0 1").as_deref(), Some("1h 1m"));
        let mem = "MemTotal:  425000 kB\nMemFree: 1 kB\nMemAvailable:  268000 kB\n";
        assert_eq!(memory(mem).as_deref(), Some("RAM 153 / 415 MB used"));
    }

    #[test]
    fn status_runs_here() {
        assert!(status().contains("load"));
    }
}
