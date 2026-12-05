//! adb helpers: wait for boot, install an APK, measure a game's real FPS from SurfaceFlinger.
use crate::paths::Paths;
use std::{
    path::Path,
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

pub fn run(p: &Paths, args: &[&str]) -> Result<String, String> {
    let out = Command::new(p.adb()).args(args).output().map_err(|e| format!("{}: {e}", p.adb().display()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Polls instead of `adb wait-for-device` so there is always a timeout.
pub fn wait_boot(p: &Paths, timeout: Duration) -> Result<Duration, String> {
    let t0 = Instant::now();
    while t0.elapsed() < timeout {
        if run(p, &["shell", "getprop", "sys.boot_completed"]).map(|s| s.trim() == "1").unwrap_or(false) {
            return Ok(t0.elapsed());
        }
        sleep(Duration::from_secs(2));
    }
    Err(format!("quá {} giây mà máy chưa boot xong (xem file log trong thư mục SDK)", timeout.as_secs()))
}

pub fn install(p: &Paths, apk: &Path) -> Result<String, String> {
    run(p, &["install", "-r", &apk.to_string_lossy()])
}

/// Picks the SurfaceFlinger layer of the game: prefer its SurfaceView (where GL/Vulkan games draw).
pub fn find_layer(list: &str, pkg: &str) -> Option<String> {
    let mine = || list.lines().map(str::trim).filter(|l| l.contains(pkg) && !l.contains("Background"));
    mine().find(|l| l.contains("SurfaceView")).or_else(|| mine().next()).map(String::from)
}

/// `dumpsys SurfaceFlinger --latency <layer>`: line 1 is the refresh period, then
/// "desired actual ready" timestamps (ns) for the last frames. Unfinished frames hold 0 or i64::MAX.
pub fn fps_from_latency(dump: &str) -> Option<f64> {
    let present: Vec<i64> = dump
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().nth(1)?.parse::<i64>().ok())
        .filter(|&t| t > 0 && t != i64::MAX)
        .collect();
    let (first, last) = (*present.first()?, *present.last()?);
    if present.len() < 3 || last <= first {
        return None;
    }
    Some((present.len() - 1) as f64 / ((last - first) as f64 / 1e9))
}

/// Samples once per second. The game must already be running in the foreground.
pub fn measure_fps(p: &Paths, pkg: &str, secs: u32) -> Result<Vec<f64>, String> {
    let list = run(p, &["shell", "dumpsys", "SurfaceFlinger", "--list"])?;
    let layer = find_layer(&list, pkg).ok_or("không thấy lớp hiển thị của game, hãy mở game lên trước")?;
    if layer.contains('\'') {
        return Err("tên lớp hiển thị chứa dấu nháy, không đo được".into());
    }
    let cmd = format!("dumpsys SurfaceFlinger --latency '{layer}'");
    let mut out = vec![];
    for _ in 0..secs {
        if let Some(f) = fps_from_latency(&run(p, &["shell", &cmd])?) {
            out.push(f);
        }
        sleep(Duration::from_secs(1));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_prefers_surfaceview() {
        let l = "Background for SurfaceView[com.g/com.g.Main](BLAST)#9\nSurfaceView[com.g/com.g.Main](BLAST)#8\ncom.g/com.g.Main#7\ncom.other/x#1";
        assert_eq!(find_layer(l, "com.g").as_deref(), Some("SurfaceView[com.g/com.g.Main](BLAST)#8"));
        assert_eq!(find_layer("com.g/com.g.Main#7", "com.g").as_deref(), Some("com.g/com.g.Main#7"));
        assert_eq!(find_layer(l, "nope"), None);
    }

    #[test]
    fn fps_from_60hz_latency() {
        let mut d = String::from("16666666\n");
        for i in 0..20i64 {
            let t = 1_000_000_000 + i * 16_666_667;
            d += &format!("{t} {t} {t}\n");
        }
        d += "0 9223372036854775807 0\n";
        let f = fps_from_latency(&d).unwrap();
        assert!((f - 60.0).abs() < 0.5, "{f}");
        assert_eq!(fps_from_latency("16666666\n"), None);
    }
}
