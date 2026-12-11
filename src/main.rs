#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod autostart;
mod detector;
mod player;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Official Silver Palace global release:
/// 2026-12-14 11:00:00 UTC+8  =  2026-12-14 03:00:00 UTC  =  2026-12-14 04:00:00 MEZ (CET)
const RELEASE_TIMESTAMP_UTC: u64 = 1_797_217_200;

fn main() {
    attach_parent_console_if_windows();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(|s| s.as_str()).unwrap_or("");

    match mode {
        "--autostart" => run_autostart(),
        "--test" | "--now" => run_release_sequence(true),
        "--install" => cmd_install(false),
        "--uninstall" => cmd_uninstall(),
        "--status" => cmd_status(false),
        "--detect" => cmd_detect(),
        "--reset" => cmd_reset(),
        "--help" | "-h" => print_help(),
        "" => {
            // Double-clicked or started without arguments:
            // If release has already happened and hasn't triggered yet, run it now.
            // Otherwise install autostart if not installed and display friendly status.
            let now = now_unix();
            if now >= RELEASE_TIMESTAMP_UTC && !autostart::is_triggered() {
                run_release_sequence(false);
            } else {
                if !autostart::is_autostart_installed() {
                    cmd_install(true);
                } else {
                    cmd_status(true);
                }
            }
        }
        other => {
            eprintln!("Unknown option: {other}");
            print_help();
            std::process::exit(1);
        }
    }
}

fn run_autostart() {
    if autostart::is_triggered() {
        return;
    }

    let now = now_unix();
    if now < RELEASE_TIMESTAMP_UTC {
        // Release hasn't happened yet — exit silently in <5ms.
        return;
    }

    // Small pause on PC boot so desktop compositor & audio device are ready.
    std::thread::sleep(Duration::from_secs(2));

    run_release_sequence(false);
}

fn run_release_sequence(is_test: bool) {
    let now = now_unix();

    if !is_test {
        // Mark triggered & remove autostart so it only plays once on the first boot after release.
        let _ = autostart::mark_triggered(now);
        let _ = autostart::uninstall_autostart();
    }

    // 1. Extract & play fullscreen intro video
    let video_dir = autostart::state_dir();
    match player::extract_intro_video(&video_dir) {
        Ok(video_path) => {
            if let Err(e) = player::play_fullscreen_video(&video_path) {
                eprintln!("[Video] {e}");
            }
        }
        Err(e) => {
            eprintln!("[Video] {e}");
        }
    }

    // 2. Immediately detect and launch Silver Palace (Standalone or Epic Games)
    match detector::detect_launcher() {
        Some(launcher) => {
            println!("Starte Launcher: {}", launcher.describe());
            if let Err(e) = detector::launch_detected(&launcher) {
                eprintln!("[Launcher] Fehler beim Starten: {e}");
            }
        }
        None => {
            let msg = "Kein Silver Palace Launcher und kein Epic Games Launcher gefunden.\n\
                       Bitte installiere den Silver Palace Launcher (offizielle Website) oder Epic Games.";
            eprintln!("[Launcher] {msg}");
            if is_test {
                show_info_dialog("Silver Palace Release Launcher", msg);
            }
        }
    }
}

fn cmd_install(gui_popup: bool) {
    match autostart::install_autostart() {
        Ok(installed_path) => {
            let status_text = build_status_summary(Some(&installed_path));
            println!("{status_text}");
            if gui_popup {
                show_info_dialog("Silver Palace Release Launcher — Bereit!", &status_text);
            }
        }
        Err(e) => {
            let msg = format!("Autostart-Installation fehlgeschlagen: {e}");
            eprintln!("{msg}");
            if gui_popup {
                show_info_dialog("Silver Palace Release Launcher — Fehler", &msg);
            }
            std::process::exit(1);
        }
    }
}

fn cmd_uninstall() {
    let _ = autostart::uninstall_autostart();
    let _ = autostart::reset_triggered();
    println!("Silver Palace Release Launcher Autostart wurde entfernt.");
}

fn cmd_status(gui_popup: bool) {
    let text = build_status_summary(None);
    println!("{text}");
    if gui_popup {
        show_info_dialog("Silver Palace Release Launcher — Status", &text);
    }
}

fn cmd_detect() {
    match detector::detect_launcher() {
        Some(found) => println!("Erkannter Launcher: {}", found.describe()),
        None => println!("Kein Silver Palace Launcher oder Epic Games Launcher gefunden."),
    }
}

fn cmd_reset() {
    match autostart::reset_triggered() {
        Ok(()) => println!("Trigger-Status zurückgesetzt. Das Intro startet wieder beim nächsten Boot nach Release."),
        Err(e) => {
            eprintln!("Fehler beim Zurücksetzen: {e}");
            std::process::exit(1);
        }
    }
}

fn build_status_summary(just_installed_path: Option<&std::path::Path>) -> String {
    let now = now_unix();
    let autostart_ok = autostart::is_autostart_installed();
    let triggered = autostart::is_triggered();
    let launcher_info = match detector::detect_launcher() {
        Some(l) => l.describe(),
        None => "Noch nicht gefunden (wird am Release-Tag automatisch erneut gesucht)".to_string(),
    };

    let countdown = if now < RELEASE_TIMESTAMP_UTC {
        let diff = RELEASE_TIMESTAMP_UTC - now;
        let days = diff / 86_400;
        let hours = (diff % 86_400) / 3_600;
        let mins = (diff % 3_600) / 60;
        format!("Noch {days} Tage, {hours} Std., {mins} Min. bis Release")
    } else {
        "Release-Zeitpunkt erreicht!".to_string()
    };

    let header = if let Some(p) = just_installed_path {
        format!("Autostart erfolgreich eingerichtet!\nInstalliert unter: {}\n\n", p.display())
    } else {
        String::new()
    };

    format!(
        "{header}\
         Silver Palace Global Release:\n\
         • 14. Dezember 2026 um 04:00 Uhr MEZ (11:00 UTC+8 / 03:00 UTC)\n\
         • Status: {countdown}\n\
         • Autostart aktiv: {}\n\
         • Bereits abgespielt: {}\n\
         • Erkannter Launcher: {launcher_info}\n\n\
         Tipp: Zum sofortigen Testen starte das Programm mit '--test'.",
        if autostart_ok { "Ja" } else { "Nein" },
        if triggered { "Ja" } else { "Nein" },
    )
}

fn print_help() {
    println!(
        "Silver Palace Release Launcher\n\
         Release: 14.12.2026 04:00 MEZ (11:00 UTC+8 / 03:00 UTC)\n\n\
         Optionen:\n\
         \x20 --install     Installiert das Programm & aktiviert Autostart\n\
         \x20 --uninstall   Entfernt Autostart\n\
         \x20 --status      Zeigt Countdown, Autostart-Status & erkannten Launcher\n\
         \x20 --detect      Prüft, ob Silver Palace / Epic Games installiert ist\n\
         \x20 --test        Spielt das Intro jetzt Fullscreen ab & startet den Launcher\n\
         \x20 --reset       Setzt den 'bereits abgespielt'-Status zurück\n\
         \x20 --autostart   Stiller Boot-Modus (wird automatisch beim PC-Start genutzt)"
    );
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(target_os = "windows")]
fn attach_parent_console_if_windows() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(target_os = "windows"))]
fn attach_parent_console_if_windows() {}

#[cfg(target_os = "windows")]
fn show_info_dialog(title: &str, message: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }

    let text_w: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let title_w: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
    const MB_OK_INFO: u32 = 0x0000_0040;
    unsafe {
        MessageBoxW(core::ptr::null_mut(), text_w.as_ptr(), title_w.as_ptr(), MB_OK_INFO);
    }
}

#[cfg(not(target_os = "windows"))]
fn show_info_dialog(_title: &str, _message: &str) {}
