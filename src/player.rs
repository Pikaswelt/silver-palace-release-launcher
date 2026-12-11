use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const EMBEDDED_VIDEO: &[u8] = include_bytes!("../assets/Silver-Palace-Intro-Schwarz.mp4");

pub fn extract_intro_video(base_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(base_dir).map_err(|e| format!("Failed to create video dir: {e}"))?;
    let video_path = base_dir.join("Silver-Palace-Intro-Schwarz.mp4");

    let needs_write = match fs::metadata(&video_path) {
        Ok(meta) => meta.len() != EMBEDDED_VIDEO.len() as u64,
        Err(_) => true,
    };

    if needs_write {
        fs::write(&video_path, EMBEDDED_VIDEO)
            .map_err(|e| format!("Failed to extract intro video: {e}"))?;
    }

    Ok(video_path)
}

pub fn play_fullscreen_video(video_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        play_windows(video_path)
    }

    #[cfg(not(target_os = "windows"))]
    {
        play_linux(video_path)
    }
}

#[cfg(target_os = "windows")]
fn play_windows(video_path: &Path) -> Result<(), String> {
    // Primary: Built-in Windows WPF MediaElement (uses Windows Media Foundation,
    // hardware-accelerated H.264 + AAC, borderless fullscreen, topmost, auto-close on end).
    let escaped_path = video_path.display().to_string().replace('\'', "''");
    let ps_script = format!(
        r#"
Add-Type -AssemblyName PresentationFramework
Add-Type -AssemblyName PresentationCore
Add-Type -AssemblyName WindowsBase

$window = New-Object System.Windows.Window
$window.WindowStyle = [System.Windows.WindowStyle]::None
$window.ResizeMode = [System.Windows.ResizeMode]::NoResize
$window.WindowState = [System.Windows.WindowState]::Maximized
$window.Topmost = $true
$window.Background = [System.Windows.Media.Brushes]::Black
$window.Cursor = [System.Windows.Input.Cursors]::None
$window.ShowInTaskbar = $false

$grid = New-Object System.Windows.Controls.Grid
$grid.Background = [System.Windows.Media.Brushes]::Black

$media = New-Object System.Windows.Controls.MediaElement
$media.Source = New-Object System.Uri('{escaped_path}')
$media.LoadedBehavior = [System.Windows.Controls.MediaState]::Manual
$media.UnloadedBehavior = [System.Windows.Controls.MediaState]::Stop
$media.Stretch = [System.Windows.Media.Stretch]::Uniform
$media.Volume = 1.0

$media.Add_MediaEnded({{
    $window.Close()
}})
$media.Add_MediaFailed({{
    $window.Close()
}})

$window.Add_KeyDown({{
    param($s, $e)
    if ($e.Key -eq [System.Windows.Input.Key]::Escape -or $e.Key -eq [System.Windows.Input.Key]::Space -or $e.Key -eq [System.Windows.Input.Key]::Enter) {{
        $window.Close()
    }}
}})
$window.Add_MouseLeftButtonDown({{
    $window.Close()
}})

# Safety timeout so it can never hang forever (video is ~3s, cap at 20s)
$timer = New-Object System.Windows.Threading.DispatcherTimer
$timer.Interval = [TimeSpan]::FromSeconds(20)
$timer.Add_Tick({{
    $timer.Stop()
    $window.Close()
}})

$window.Add_Loaded({{
    $window.Activate() | Out-Null
    $window.Focus() | Out-Null
    $timer.Start()
    $media.Play()
}})

$grid.Children.Add($media) | Out-Null
$window.Content = $grid
$window.ShowDialog() | Out-Null
"#
    );

    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status();

    if let Ok(s) = status {
        if s.success() {
            return Ok(());
        }
    }

    // Fallback players if WPF/PowerShell was unavailable
    let video_str = video_path.to_string_lossy().to_string();
    let fallbacks: &[(&str, &[&str])] = &[
        (
            "mpv",
            &[
                "--fs",
                "--ontop",
                "--no-osc",
                "--really-quiet",
                "--keep-open=no",
                &video_str,
            ],
        ),
        (
            "vlc",
            &[
                "--fullscreen",
                "--play-and-exit",
                "--no-video-title-show",
                "--no-osd",
                &video_str,
            ],
        ),
        (
            "ffplay",
            &["-fs", "-autoexit", "-loglevel", "quiet", &video_str],
        ),
    ];

    for (bin, args) in fallbacks {
        if let Ok(s) = Command::new(bin)
            .args(*args)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
        {
            if s.success() {
                return Ok(());
            }
        }
    }

    Err("Could not play fullscreen video on Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
fn play_linux(video_path: &Path) -> Result<(), String> {
    let video_str = video_path.to_string_lossy().to_string();
    let players: &[(&str, Vec<&str>)] = &[
        (
            "mpv",
            vec![
                "--fs",
                "--ontop",
                "--no-osc",
                "--no-osd-bar",
                "--really-quiet",
                "--keep-open=no",
                &video_str,
            ],
        ),
        (
            "vlc",
            vec![
                "--fullscreen",
                "--play-and-exit",
                "--no-video-title-show",
                "--no-osd",
                "--quiet",
                &video_str,
            ],
        ),
        (
            "ffplay",
            vec!["-fs", "-autoexit", "-loglevel", "quiet", &video_str],
        ),
        ("gst-play-1.0", vec!["--fullscreen", &video_str]),
        ("celluloid", vec!["--mpv-fs", &video_str]),
        ("totem", vec!["--fullscreen", "--quit", &video_str]),
    ];

    for (bin, args) in players {
        if command_exists(bin) {
            if let Ok(status) = Command::new(bin).args(args).status() {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }

    if command_exists("xdg-open") {
        let _ = Command::new("xdg-open").arg(&video_str).spawn();
        std::thread::sleep(std::time::Duration::from_secs(4));
        return Ok(());
    }

    Err(
        "No supported video player found on Linux (install mpv, vlc, or ffmpeg/ffplay)."
            .to_string(),
    )
}

#[cfg(not(target_os = "windows"))]
fn command_exists(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
