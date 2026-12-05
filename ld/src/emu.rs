//! Starts Google's emulator with hardware acceleration (WHPX/AEHD) and a chosen GPU backend.
use crate::paths::Paths;
use std::{
    fs::File,
    process::{Child, Command, Stdio},
    str::FromStr,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gpu {
    Auto,
    Host,
    AngleIndirect,
    SwangleIndirect,
    SwiftshaderIndirect,
}

impl Gpu {
    pub fn flag(self) -> &'static str {
        match self {
            Gpu::Auto => "auto",
            Gpu::Host => "host",
            Gpu::AngleIndirect => "angle_indirect",
            Gpu::SwangleIndirect => "swangle_indirect",
            Gpu::SwiftshaderIndirect => "swiftshader_indirect",
        }
    }
}

impl FromStr for Gpu {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        [Gpu::Auto, Gpu::Host, Gpu::AngleIndirect, Gpu::SwangleIndirect, Gpu::SwiftshaderIndirect]
            .into_iter()
            .find(|g| g.flag() == s)
            .ok_or_else(|| format!("gpu '{s}' không hợp lệ (auto|host|angle_indirect|swangle_indirect|swiftshader_indirect)"))
    }
}

pub struct Opts {
    pub avd: String,
    pub gpu: Gpu,
    pub cores: u32,
    pub ram_mb: u32,
    pub boot_anim: bool,
}

/// `-accel on` makes the emulator fail loudly instead of silently running without acceleration.
pub fn args(o: &Opts) -> Vec<String> {
    let mut v: Vec<String> = ["-avd", &o.avd, "-accel", "on", "-gpu", o.gpu.flag()]
        .iter()
        .map(|s| s.to_string())
        .collect();
    v.extend(["-cores".into(), o.cores.to_string(), "-memory".into(), o.ram_mb.to_string()]);
    if !o.boot_anim {
        v.push("-no-boot-anim".into());
    }
    v
}

fn base(p: &Paths, program: std::path::PathBuf) -> Command {
    let mut c = Command::new(program);
    c.env("ANDROID_SDK_ROOT", &p.sdk).env("ANDROID_AVD_HOME", &p.avd_home);
    c
}

pub fn accel_check(p: &Paths) -> Result<String, String> {
    let out = base(p, p.emulator())
        .arg("-accel-check")
        .output()
        .map_err(|e| format!("{}: {e}", p.emulator().display()))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() { Ok(text) } else { Err(text) }
}

/// The emulator is chatty, so its output goes to a log file next to the SDK.
pub fn launch(p: &Paths, o: &Opts) -> Result<(Child, std::path::PathBuf), String> {
    let log = p.sdk.join(format!("emulator-{}.log", o.avd));
    let f = File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
    let child = base(p, p.emulator())
        .args(args(o))
        .stdout(Stdio::from(f.try_clone().map_err(|e| e.to_string())?))
        .stderr(Stdio::from(f))
        .spawn()
        .map_err(|e| format!("{}: {e}", p.emulator().display()))?;
    Ok((child, log))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Opts {
        Opts { avd: "lite12".into(), gpu: Gpu::Host, cores: 2, ram_mb: 2048, boot_anim: false }
    }

    #[test]
    fn args_force_accel_and_gpu() {
        let a = args(&opts()).join(" ");
        assert_eq!(a, "-avd lite12 -accel on -gpu host -cores 2 -memory 2048 -no-boot-anim");
    }

    #[test]
    fn bootanim_flag_toggles() {
        let mut o = opts();
        o.boot_anim = true;
        assert!(!args(&o).contains(&"-no-boot-anim".to_string()));
    }

    #[test]
    fn gpu_parse() {
        assert_eq!("angle_indirect".parse::<Gpu>(), Ok(Gpu::AngleIndirect));
        assert!("opengl".parse::<Gpu>().is_err());
    }
}
