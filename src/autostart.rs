use std::fs;
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const APP_ID: &str = "SilverPalaceReleaseLauncher";

pub fn state_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join(APP_ID);
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile).join(".silver-palace-release-launcher");
        }
        PathBuf::from(".")
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_STATE_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("silver-palace-release-launcher");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("state")
                .join("silver-palace-release-launcher");
        }
        PathBuf::from("/tmp/silver-palace-release-launcher")
    }
}

pub fn install_binary_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        state_dir().join("silver-palace-launcher.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("bin")
                .join("silver-palace-launcher");
        }
        PathBuf::from("/usr/local/bin/silver-palace-launcher")
    }
}

pub fn triggered_flag_path() -> PathBuf {
    state_dir().join("triggered.flag")
}

pub fn is_triggered() -> bool {
    triggered_flag_path().exists()
}

pub fn mark_triggered(timestamp_secs: u64) -> Result<(), String> {
    let dir = state_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create state dir: {e}"))?;
    let content = format!(
        "{{\"triggered\":true,\"triggered_at_unix\":{timestamp_secs}}}\n"
    );
    fs::write(triggered_flag_path(), content)
        .map_err(|e| format!("Failed to write triggered flag: {e}"))
}

pub fn reset_triggered() -> Result<(), String> {
    let p = triggered_flag_path();
    if p.exists() {
        fs::remove_file(&p).map_err(|e| format!("Failed to remove triggered flag: {e}"))?;
    }
    Ok(())
}

/// Copies the currently running executable into the persistent user install location
/// (unless already running from there) and registers autostart.
pub fn install_autostart() -> Result<PathBuf, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot determine executable path: {e}"))?;
    let target_exe = install_binary_path();

    if let Some(parent) = target_exe.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create install dir: {e}"))?;
    }

    let same_file = fs::canonicalize(&current_exe).ok() == fs::canonicalize(&target_exe).ok();
    if !same_file {
        fs::copy(&current_exe, &target_exe)
            .map_err(|e| format!("Failed to copy binary to {}: {e}", target_exe.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target_exe, fs::Permissions::from_mode(0o755));
        }
    }

    register_autostart_entry(&target_exe)?;
    Ok(target_exe)
}

pub fn register_autostart_entry(exe_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let value = format!("\"{}\" --autostart", exe_path.display());
        let status = Command::new("reg.exe")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                APP_ID,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to run reg.exe: {e}"))?;

        if !status.success() {
            return Err("reg.exe failed to register Windows autostart entry".to_string());
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let autostart_dir = linux_autostart_dir()?;
        fs::create_dir_all(&autostart_dir)
            .map_err(|e| format!("Failed to create autostart dir: {e}"))?;
        let desktop_file = autostart_dir.join("silver-palace-release-launcher.desktop");
        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Silver Palace Release Launcher\n\
             Comment=Plays the Silver Palace intro on release day and launches the game\n\
             Exec=\"{}\" --autostart\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n",
            exe_path.display()
        );
        fs::write(&desktop_file, content)
            .map_err(|e| format!("Failed to write desktop file: {e}"))?;
        Ok(())
    }
}

pub fn uninstall_autostart() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("reg.exe")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                APP_ID,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(autostart_dir) = linux_autostart_dir() {
            let desktop_file = autostart_dir.join("silver-palace-release-launcher.desktop");
            if desktop_file.exists() {
                fs::remove_file(&desktop_file)
                    .map_err(|e| format!("Failed to remove autostart desktop file: {e}"))?;
            }
        }
        Ok(())
    }
}

pub fn is_autostart_installed() -> bool {
    #[cfg(target_os = "windows")]
    {
        Command::new("reg.exe")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                APP_ID,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[cfg(not(target_os = "windows"))]
    {
        linux_autostart_dir()
            .map(|d| d.join("silver-palace-release-launcher.desktop").exists())
            .unwrap_or(false)
    }
}

#[cfg(not(target_os = "windows"))]
fn linux_autostart_dir() -> Result<PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Ok(PathBuf::from(xdg).join("autostart"));
        }
    }
    let home = std::env::var("HOME").map_err(|_| "HOME environment variable not set".to_string())?;
    Ok(PathBuf::from(home).join(".config").join("autostart"))
}
