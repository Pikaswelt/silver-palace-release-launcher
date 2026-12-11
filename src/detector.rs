use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum DetectedLauncher {
    StandaloneExe {
        label: String,
        exe_path: PathBuf,
        working_dir: Option<PathBuf>,
    },
    Shortcut {
        label: String,
        path: PathBuf,
    },
    UriLaunch {
        label: String,
        uri: String,
    },
    CommandLaunch {
        label: String,
        program: String,
        args: Vec<String>,
    },
}

impl DetectedLauncher {
    pub fn describe(&self) -> String {
        match self {
            DetectedLauncher::StandaloneExe { label, exe_path, .. } => {
                format!("{label} ({})", exe_path.display())
            }
            DetectedLauncher::Shortcut { label, path } => {
                format!("{label} ({})", path.display())
            }
            DetectedLauncher::UriLaunch { label, uri } => format!("{label} ({uri})"),
            DetectedLauncher::CommandLaunch {
                label,
                program,
                args,
            } => format!("{label} ({program} {})", args.join(" ")),
        }
    }
}

pub fn detect_launcher() -> Option<DetectedLauncher> {
    #[cfg(target_os = "windows")]
    {
        detect_windows()
    }

    #[cfg(not(target_os = "windows"))]
    {
        detect_linux()
    }
}

pub fn launch_detected(launcher: &DetectedLauncher) -> Result<(), String> {
    match launcher {
        DetectedLauncher::StandaloneExe {
            exe_path,
            working_dir,
            ..
        } => {
            let mut cmd = Command::new(exe_path);
            if let Some(dir) = working_dir {
                cmd.current_dir(dir);
            } else if let Some(parent) = exe_path.parent() {
                cmd.current_dir(parent);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to start {}: {e}", exe_path.display()))?;
            Ok(())
        }
        DetectedLauncher::Shortcut { path, .. } => launch_path_or_uri(&path.to_string_lossy()),
        DetectedLauncher::UriLaunch { uri, .. } => launch_path_or_uri(uri),
        DetectedLauncher::CommandLaunch { program, args, .. } => {
            Command::new(program)
                .args(args)
                .spawn()
                .map_err(|e| format!("Failed to run {program}: {e}"))?;
            Ok(())
        }
    }
}

fn launch_path_or_uri(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd.exe")
            .args(["/C", "start", "", target])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open {target}: {e}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Failed to open {target} via xdg-open: {e}"))?;
        Ok(())
    }
}

// ============================================================================
// WINDOWS DETECTION
// ============================================================================
#[cfg(target_os = "windows")]
fn detect_windows() -> Option<DetectedLauncher> {
    // 1. Standalone Silver Palace Launcher via Windows Registry (Uninstall keys)
    if let Some(found) = detect_windows_registry_standalone() {
        return Some(found);
    }

    // 2. Standalone Silver Palace Launcher via common install paths across all drives
    if let Some(found) = detect_windows_common_dirs() {
        return Some(found);
    }

    // 3. Epic Games Store: Silver Palace manifest (.item) -> instant deep-link launch
    if let Some(found) = detect_windows_epic_manifest() {
        return Some(found);
    }

    // 4. Start Menu / Desktop shortcut matching Silver Palace
    if let Some(found) = detect_windows_shortcuts() {
        return Some(found);
    }

    // 5. Fallback: Bare Epic Games Launcher (if installed)
    if let Some(found) = detect_windows_epic_launcher_fallback() {
        return Some(found);
    }

    None
}

#[cfg(target_os = "windows")]
fn detect_windows_registry_standalone() -> Option<DetectedLauncher> {
    let ps = r#"
$roots = @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
foreach ($r in $roots) {
    Get-ItemProperty $r -ErrorAction SilentlyContinue | Where-Object {
        $_.DisplayName -match 'Silver\s*Palace'
    } | ForEach-Object {
        if ($_.InstallLocation) { Write-Output "DIR|$($_.InstallLocation)" }
        if ($_.DisplayIcon) { Write-Output "ICON|$($_.DisplayIcon)" }
        if ($_.UninstallString) { Write-Output "UNINST|$($_.UninstallString)" }
    }
}
"#;
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            ps,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("DIR|") {
            let dir = PathBuf::from(rest.trim().trim_matches('"'));
            if let Some(exe) = find_silver_palace_exe_in_dir(&dir) {
                return Some(DetectedLauncher::StandaloneExe {
                    label: "Silver Palace Standalone Launcher (Registry)".to_string(),
                    working_dir: exe.parent().map(|p| p.to_path_buf()),
                    exe_path: exe,
                });
            }
        } else if let Some(rest) = trimmed.strip_prefix("ICON|") {
            let raw = rest.split(',').next().unwrap_or("").trim().trim_matches('"');
            let p = PathBuf::from(raw);
            if p.is_file() && is_exe(&p) {
                return Some(DetectedLauncher::StandaloneExe {
                    label: "Silver Palace Standalone Launcher (Registry Icon)".to_string(),
                    working_dir: p.parent().map(|d| d.to_path_buf()),
                    exe_path: p,
                });
            }
        } else if let Some(rest) = trimmed.strip_prefix("UNINST|") {
            let raw = rest.trim().trim_matches('"');
            if let Some(parent) = Path::new(raw).parent() {
                if let Some(exe) = find_silver_palace_exe_in_dir(parent) {
                    return Some(DetectedLauncher::StandaloneExe {
                        label: "Silver Palace Standalone Launcher (Registry)".to_string(),
                        working_dir: exe.parent().map(|p| p.to_path_buf()),
                        exe_path: exe,
                    });
                }
            }
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn detect_windows_common_dirs() -> Option<DetectedLauncher> {
    let relative_candidates = [
        r"Program Files\SilverPalaceLauncherGlobal",
        r"Program Files\SilverPalaceGamesGlobal\Silver Palace",
        r"Program Files\SilverPalaceGamesGlobal",
        r"Program Files\Silver Palace",
        r"Program Files\SilverPalace",
        r"Program Files (x86)\SilverPalaceGamesGlobal\Silver Palace",
        r"Program Files (x86)\Silver Palace",
        r"SilverPalaceGamesGlobal\Silver Palace",
        r"SilverPalaceGamesGlobal",
        r"Games\Silver Palace",
        r"Games\SilverPalace",
        r"Silver Palace",
    ];

    for drive_letter in ['C', 'D', 'E', 'F', 'G', 'H'] {
        let drive_root = format!("{drive_letter}:\\");
        if !Path::new(&drive_root).exists() {
            continue;
        }
        for rel in &relative_candidates {
            let dir = PathBuf::from(&drive_root).join(rel);
            if dir.is_dir() {
                if let Some(exe) = find_silver_palace_exe_in_dir(&dir) {
                    return Some(DetectedLauncher::StandaloneExe {
                        label: "Silver Palace Standalone Launcher".to_string(),
                        working_dir: exe.parent().map(|p| p.to_path_buf()),
                        exe_path: exe,
                    });
                }
            }
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn find_silver_palace_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    // Preferred launcher filenames first
    let exact_names = [
        "launcher.exe",
        "Launcher.exe",
        "SilverPalaceLauncher.exe",
        "Silver Palace Launcher.exe",
        "SilverPalace.exe",
        "Silver Palace.exe",
        "ElementaLauncher.exe",
        r"SilverPalace\Binaries\Win64\SilverPalaceClient.exe",
        r"SilverPalace\Binaries\Win64\SilverPalace.exe",
    ];

    for name in &exact_names {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // Scan immediate directory & one level deep for *launcher*.exe or *silver*palace*.exe
    if let Ok(entries) = fs::read_dir(dir) {
        let mut fallback_exe: Option<PathBuf> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && is_exe(&path) {
                let lower = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if lower.contains("unins") || lower.contains("crash") || lower.contains("setup") {
                    continue;
                }
                if lower.contains("launcher") {
                    return Some(path);
                }
                if lower.contains("silver") && fallback_exe.is_none() {
                    fallback_exe = Some(path);
                }
            }
        }
        if fallback_exe.is_some() {
            return fallback_exe;
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn detect_windows_epic_manifest() -> Option<DetectedLauncher> {
    let manifest_dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let entries = fs::read_dir(&manifest_dir).ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };

        let display_name = extract_json_string(&content, "DisplayName").unwrap_or_default();
        let app_name = extract_json_string(&content, "AppName").unwrap_or_default();
        let install_loc = extract_json_string(&content, "InstallLocation").unwrap_or_default();

        let matches = contains_silver_palace(&display_name)
            || contains_silver_palace(&app_name)
            || contains_silver_palace(&install_loc);

        if !matches {
            continue;
        }

        let ns = extract_json_string(&content, "CatalogNamespace");
        let item_id = extract_json_string(&content, "CatalogItemId");

        if let (Some(ns), Some(item_id)) = (ns, item_id) {
            if !ns.is_empty() && !item_id.is_empty() && !app_name.is_empty() {
                let uri = format!(
                    "com.epicgames.launcher://apps/{ns}%3A{item_id}%3A{app_name}?action=launch&silent=true"
                );
                return Some(DetectedLauncher::UriLaunch {
                    label: format!("Epic Games — {}", if display_name.is_empty() { "Silver Palace" } else { &display_name }),
                    uri,
                });
            }
        }

        if !app_name.is_empty() {
            let uri = format!("com.epicgames.launcher://apps/{app_name}?action=launch&silent=true");
            return Some(DetectedLauncher::UriLaunch {
                label: "Epic Games — Silver Palace".to_string(),
                uri,
            });
        }

        // Fallback to LaunchExecutable inside InstallLocation
        if let Some(launch_exe) = extract_json_string(&content, "LaunchExecutable") {
            let full = PathBuf::from(&install_loc).join(launch_exe);
            if full.is_file() {
                return Some(DetectedLauncher::StandaloneExe {
                    label: "Epic Games — Silver Palace (Direct)".to_string(),
                    working_dir: Some(PathBuf::from(&install_loc)),
                    exe_path: full,
                });
            }
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn detect_windows_shortcuts() -> Option<DetectedLauncher> {
    let mut dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        dirs.push(PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        dirs.push(PathBuf::from(profile).join("Desktop"));
    }
    if let Ok(public) = std::env::var("PUBLIC") {
        dirs.push(PathBuf::from(public).join("Desktop"));
    }

    for dir in dirs {
        if let Some(found) = search_shortcut_recursive(&dir, 0) {
            return Some(DetectedLauncher::Shortcut {
                label: "Silver Palace Shortcut".to_string(),
                path: found,
            });
        }
    }

    None
}

#[cfg(target_os = "windows")]
fn search_shortcut_recursive(dir: &Path, depth: u8) -> Option<PathBuf> {
    if depth > 3 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = search_shortcut_recursive(&path, depth + 1) {
                return Some(found);
            }
        } else if path.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "lnk" || ext == "url" {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                if contains_silver_palace(name) && !name.to_ascii_lowercase().contains("unins") {
                    return Some(path);
                }
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn detect_windows_epic_launcher_fallback() -> Option<DetectedLauncher> {
    let candidates = [
        r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
        r"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe",
        r"C:\Program Files\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
        r"D:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
        r"D:\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
    ];
    for c in &candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(DetectedLauncher::StandaloneExe {
                label: "Epic Games Launcher".to_string(),
                working_dir: p.parent().map(|d| d.to_path_buf()),
                exe_path: p,
            });
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn is_exe(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("exe"))
        .unwrap_or(false)
}

// ============================================================================
// LINUX DETECTION
// ============================================================================
#[cfg(not(target_os = "windows"))]
fn detect_linux() -> Option<DetectedLauncher> {
    let home = std::env::var("HOME").ok().map(PathBuf::from)?;

    // 1. Heroic Games Launcher / Legendary (Epic Games on Linux)
    if let Some(found) = detect_linux_heroic(&home) {
        return Some(found);
    }

    // 2. Lutris installed game matching Silver Palace
    if let Some(found) = detect_linux_lutris(&home) {
        return Some(found);
    }

    // 3. Desktop shortcut (.desktop) matching Silver Palace
    if let Some(found) = detect_linux_desktop_entries(&home) {
        return Some(found);
    }

    // 4. Fallback: Heroic Games Launcher or Lutris if installed
    if command_exists("heroic") {
        return Some(DetectedLauncher::CommandLaunch {
            label: "Heroic Games Launcher (Epic Games)".to_string(),
            program: "heroic".to_string(),
            args: vec![],
        });
    }
    if flatpak_app_installed("com.heroicgameslauncher.hgl") {
        return Some(DetectedLauncher::CommandLaunch {
            label: "Heroic Games Launcher Flatpak (Epic Games)".to_string(),
            program: "flatpak".to_string(),
            args: vec!["run".to_string(), "com.heroicgameslauncher.hgl".to_string()],
        });
    }
    if command_exists("lutris") {
        return Some(DetectedLauncher::CommandLaunch {
            label: "Lutris".to_string(),
            program: "lutris".to_string(),
            args: vec![],
        });
    }

    None
}

#[cfg(not(target_os = "windows"))]
fn detect_linux_heroic(home: &Path) -> Option<DetectedLauncher> {
    let installed_paths = [
        (
            home.join(".config/heroic/legendaryConfig/legendary/installed.json"),
            false,
        ),
        (
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json"),
            true,
        ),
        (home.join(".config/legendary/installed.json"), false),
    ];

    for (path, is_flatpak) in &installed_paths {
        if let Ok(content) = fs::read_to_string(path) {
            if let Some(app_name) = find_silver_palace_app_name_in_legendary(&content) {
                let uri = format!("heroic://launch/legendary/{app_name}");
                if *is_flatpak && flatpak_app_installed("com.heroicgameslauncher.hgl") {
                    return Some(DetectedLauncher::CommandLaunch {
                        label: "Heroic Games Launcher (Epic — Silver Palace)".to_string(),
                        program: "flatpak".to_string(),
                        args: vec![
                            "run".to_string(),
                            "com.heroicgameslauncher.hgl".to_string(),
                            uri,
                        ],
                    });
                }
                return Some(DetectedLauncher::UriLaunch {
                    label: "Heroic Games Launcher (Epic — Silver Palace)".to_string(),
                    uri,
                });
            }
        }
    }

    None
}

#[cfg(not(target_os = "windows"))]
fn find_silver_palace_app_name_in_legendary(content: &str) -> Option<String> {
    // Legendary installed.json maps "<app_name>": { "app_name": "...", "title": "Silver Palace", ... }
    // Scan object blocks for title containing "silver palace" and extract nearest "app_name".
    let lower = content.to_ascii_lowercase();
    let idx = lower.find("silver palace").or_else(|| lower.find("silverpalace"))?;
    let start = idx.saturating_sub(600);
    let end = (idx + 600).min(content.len());
    let slice = &content[start..end];
    extract_json_string(slice, "app_name")
}

#[cfg(not(target_os = "windows"))]
fn detect_linux_lutris(home: &Path) -> Option<DetectedLauncher> {
    let games_dir = home.join(".config/lutris/games");
    let entries = fs::read_dir(&games_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if contains_silver_palace(name) {
            let slug = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("silver-palace")
                .split('-')
                .take_while(|part| !part.chars().all(|c| c.is_ascii_digit()))
                .collect::<Vec<_>>()
                .join("-");
            let target = format!("lutris:rungame/{slug}");
            if command_exists("lutris") {
                return Some(DetectedLauncher::CommandLaunch {
                    label: "Lutris — Silver Palace".to_string(),
                    program: "lutris".to_string(),
                    args: vec![target],
                });
            }
            return Some(DetectedLauncher::UriLaunch {
                label: "Lutris — Silver Palace".to_string(),
                uri: target,
            });
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn detect_linux_desktop_entries(home: &Path) -> Option<DetectedLauncher> {
    let dirs = [
        home.join(".local/share/applications"),
        home.join("Desktop"),
        PathBuf::from("/usr/share/applications"),
    ];

    for dir in &dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            if content.contains("silver-palace-release-launcher") {
                continue;
            }
            if contains_silver_palace(&content) {
                for line in content.lines() {
                    if let Some(exec_val) = line.strip_prefix("Exec=") {
                        let cleaned = exec_val
                            .replace("%U", "")
                            .replace("%u", "")
                            .replace("%F", "")
                            .replace("%f", "")
                            .trim()
                            .to_string();
                        if !cleaned.is_empty() {
                            return Some(DetectedLauncher::CommandLaunch {
                                label: format!("Desktop Launcher ({})", path.display()),
                                program: "sh".to_string(),
                                args: vec!["-c".to_string(), cleaned],
                            });
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(not(target_os = "windows"))]
fn command_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
fn flatpak_app_installed(app_id: &str) -> bool {
    Command::new("flatpak")
        .args(["info", app_id])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// ============================================================================
// HELPERS
// ============================================================================
fn contains_silver_palace(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("silver palace")
        || lower.contains("silverpalace")
        || lower.contains("silver-palace")
        || lower.contains("silver_palace")
}

/// Lightweight JSON string extractor for `"key": "value"` pairs (handles `\\` and `\"`).
fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(pos) = json[search_from..].find(&needle) {
        let after_key = search_from + pos + needle.len();
        let rest = &json[after_key..];
        let trimmed = rest.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val_start = after_colon.trim_start();
            if let Some(quoted) = val_start.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = quoted.chars();
                while let Some(ch) = chars.next() {
                    if ch == '\\' {
                        if let Some(esc) = chars.next() {
                            match esc {
                                'n' => out.push('\n'),
                                'r' => out.push('\r'),
                                't' => out.push('\t'),
                                '"' => out.push('"'),
                                '\\' => out.push('\\'),
                                '/' => out.push('/'),
                                other => {
                                    out.push('\\');
                                    out.push(other);
                                }
                            }
                        }
                    } else if ch == '"' {
                        return Some(out);
                    } else {
                        out.push(ch);
                    }
                }
            }
        }
        search_from = after_key;
    }
    None
}
