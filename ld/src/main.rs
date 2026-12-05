mod adb;
mod emu;
mod paths;

use std::{env, path::Path, process::ExitCode, time::Duration};

const USAGE: &str = "ld: chạy Android Emulator của Google bằng WHPX/AEHD
  ld check                       kiểm tra ảo hóa (emulator -accel-check)
  ld run --avd TÊN [--gpu MODE] [--cores N] [--ram MB] [--boot-anim]
  ld install FILE.apk
  ld fps GÓI [--secs 10]         đo FPS thật của game đang mở
  ld stop
Tùy chọn chung: --sdk THƯ_MỤC (hoặc biến LITEDROID_SDK), --avd-home THƯ_MỤC
GPU: auto | host | angle_indirect | swangle_indirect | swiftshader_indirect";

fn opt(a: &[String], name: &str) -> Option<String> {
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned()
}

fn num(a: &[String], name: &str, default: u32) -> Result<u32, String> {
    opt(a, name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{name} phải là số")))
}

/// First argument that is not an option or an option's value.
fn positional(a: &[String]) -> Option<&String> {
    let with_value = ["--sdk", "--avd-home", "--avd", "--gpu", "--cores", "--ram", "--secs"];
    let mut skip = false;
    a.iter().skip(1).find(|x| {
        if skip {
            skip = false;
            return false;
        }
        if with_value.contains(&x.as_str()) {
            skip = true;
            return false;
        }
        !x.starts_with("--")
    })
}

fn run(a: Vec<String>) -> Result<(), String> {
    let cmd = a.first().map(String::as_str).unwrap_or("");
    let exe_dir = env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let p = paths::Paths::resolve(opt(&a, "--sdk"), opt(&a, "--avd-home"), &|k| env::var(k).ok(), &exe_dir);

    match cmd {
        "check" => match emu::accel_check(&p) {
            Ok(t) => println!("{}\nẢo hóa dùng được.", t.trim()),
            Err(t) => return Err(format!("ảo hóa chưa dùng được:\n{}", t.trim())),
        },
        "run" => {
            let o = emu::Opts {
                avd: opt(&a, "--avd").ok_or("thiếu --avd TÊN")?,
                gpu: opt(&a, "--gpu").map_or(Ok(emu::Gpu::Auto), |g| g.parse())?,
                cores: num(&a, "--cores", 2)?,
                ram_mb: num(&a, "--ram", 2048)?,
                boot_anim: a.iter().any(|x| x == "--boot-anim"),
            };
            let (_child, log) = emu::launch(&p, &o)?;
            println!("Đang khởi động '{}' (log: {})...", o.avd, log.display());
            let t = adb::wait_boot(&p, Duration::from_secs(300))?;
            println!("Boot xong sau {:.1} giây.", t.as_secs_f64());
        }
        "install" => {
            let apk = positional(&a).ok_or("thiếu đường dẫn file .apk")?;
            println!("{}", adb::install(&p, Path::new(apk))?.trim());
        }
        "fps" => {
            let pkg = positional(&a).ok_or("thiếu tên gói, ví dụ com.example.game")?;
            let v = adb::measure_fps(&p, pkg, num(&a, "--secs", 10)?)?;
            if v.is_empty() {
                return Err("không đo được khung hình nào (game có đang chạy ở màn hình chính không?)".into());
            }
            let avg = v.iter().sum::<f64>() / v.len() as f64;
            let min = v.iter().cloned().fold(f64::MAX, f64::min);
            println!("FPS trung bình {avg:.1}, thấp nhất {min:.1} ({} mẫu)", v.len());
        }
        "stop" => {
            adb::run(&p, &["emu", "kill"])?;
            println!("Đã gửi lệnh tắt.");
        }
        _ => println!("{USAGE}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}
