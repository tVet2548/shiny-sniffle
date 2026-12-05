//! Where the SDK lives. Nothing is hardcoded: argument > environment > folder next to the exe.
use std::path::{Path, PathBuf};

pub struct Paths {
    pub sdk: PathBuf,
    pub avd_home: PathBuf,
}

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

impl Paths {
    pub fn resolve(
        sdk_arg: Option<String>,
        avd_arg: Option<String>,
        env: &dyn Fn(&str) -> Option<String>,
        exe_dir: &Path,
    ) -> Paths {
        let sdk = sdk_arg
            .or_else(|| env("LITEDROID_SDK"))
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.join("sdk"));
        let avd_home = avd_arg
            .or_else(|| env("ANDROID_AVD_HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| sdk.join("avd"));
        Paths { sdk, avd_home }
    }
    pub fn emulator(&self) -> PathBuf {
        self.sdk.join("emulator").join(format!("emulator{EXE}"))
    }
    pub fn adb(&self) -> PathBuf {
        self.sdk.join("platform-tools").join(format!("adb{EXE}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_arg_then_env_then_exe_dir() {
        let none = |_: &str| None;
        let p = Paths::resolve(None, None, &none, Path::new("/x"));
        assert_eq!(p.sdk, PathBuf::from("/x/sdk"));
        assert_eq!(p.avd_home, PathBuf::from("/x/sdk/avd"));
        let env = |k: &str| (k == "LITEDROID_SDK").then(|| "/e".to_string());
        assert_eq!(Paths::resolve(None, None, &env, Path::new("/x")).sdk, PathBuf::from("/e"));
        assert_eq!(Paths::resolve(Some("/a".into()), None, &env, Path::new("/x")).sdk, PathBuf::from("/a"));
    }
}
