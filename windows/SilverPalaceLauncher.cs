using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using Microsoft.Win32;

namespace SilverPalaceReleaseLauncher
{
    internal static class Program
    {
        // Official Silver Palace Global Release:
        // 2026-12-14 11:00:00 UTC+8 = 2026-12-14 03:00:00 UTC = 2026-12-14 04:00:00 MEZ (CET)
        private static readonly DateTime ReleaseTimeUtc = new DateTime(2026, 12, 14, 3, 0, 0, DateTimeKind.Utc);
        private const string AppId = "SilverPalaceReleaseLauncher";
        private const string VideoResourceName = "Silver-Palace-Intro-Schwarz.mp4";
        private const string RunRegPath = @"Software\Microsoft\Windows\CurrentVersion\Run";

        [DllImport("kernel32.dll")]
        private static extern bool AttachConsole(int dwProcessId);
        private const int ATTACH_PARENT_PROCESS = -1;

        [STAThread]
        public static int Main(string[] args)
        {
            AttachConsole(ATTACH_PARENT_PROCESS);

            string mode = (args != null && args.Length > 0) ? args[0].Trim().ToLowerInvariant() : "";

            switch (mode)
            {
                case "--autostart":
                    RunAutostart();
                    return 0;
                case "--test":
                case "--now":
                    RunReleaseSequence(true);
                    return 0;
                case "--install":
                    return CmdInstall(false);
                case "--uninstall":
                    CmdUninstall();
                    return 0;
                case "--status":
                    CmdStatus(false);
                    return 0;
                case "--detect":
                    CmdDetect();
                    return 0;
                case "--reset":
                    ResetTriggered();
                    Console.WriteLine("Trigger-Status zurueckgesetzt.");
                    return 0;
                case "--help":
                case "-h":
                case "/?":
                    PrintHelp();
                    return 0;
                case "":
                    if (DateTime.UtcNow >= ReleaseTimeUtc && !IsTriggered())
                    {
                        RunReleaseSequence(false);
                        return 0;
                    }
                    if (!IsAutostartInstalled())
                    {
                        return CmdInstall(true);
                    }
                    CmdStatus(true);
                    return 0;
                default:
                    Console.Error.WriteLine("Unbekannte Option: " + mode);
                    PrintHelp();
                    return 1;
            }
        }

        private static string StateDir
        {
            get
            {
                string localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                return Path.Combine(localAppData, AppId);
            }
        }

        private static string InstalledExePath
        {
            get { return Path.Combine(StateDir, "silver-palace-launcher.exe"); }
        }

        private static string TriggeredFlagPath
        {
            get { return Path.Combine(StateDir, "triggered.flag"); }
        }

        private static bool IsTriggered()
        {
            return File.Exists(TriggeredFlagPath);
        }

        private static void MarkTriggered()
        {
            try
            {
                Directory.CreateDirectory(StateDir);
                File.WriteAllText(
                    TriggeredFlagPath,
                    "{\"triggered\":true,\"triggered_at_utc\":\"" + DateTime.UtcNow.ToString("o") + "\"}\n",
                    Encoding.UTF8
                );
            }
            catch { }
        }

        private static void ResetTriggered()
        {
            try
            {
                if (File.Exists(TriggeredFlagPath))
                {
                    File.Delete(TriggeredFlagPath);
                }
            }
            catch { }
        }

        private static bool IsAutostartInstalled()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(RunRegPath, false))
                {
                    return key != null && key.GetValue(AppId) != null;
                }
            }
            catch
            {
                return false;
            }
        }

        private static string InstallAutostart()
        {
            Directory.CreateDirectory(StateDir);
            string currentExe = Process.GetCurrentProcess().MainModule.FileName;
            string targetExe = InstalledExePath;

            if (!string.Equals(Path.GetFullPath(currentExe), Path.GetFullPath(targetExe), StringComparison.OrdinalIgnoreCase))
            {
                File.Copy(currentExe, targetExe, true);
            }

            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(RunRegPath))
            {
                key.SetValue(AppId, "\"" + targetExe + "\" --autostart", RegistryValueKind.String);
            }

            return targetExe;
        }

        private static void UninstallAutostart()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(RunRegPath, true))
                {
                    if (key != null)
                    {
                        key.DeleteValue(AppId, false);
                    }
                }
            }
            catch { }
        }

        private static void RunAutostart()
        {
            if (IsTriggered())
            {
                return;
            }
            if (DateTime.UtcNow < ReleaseTimeUtc)
            {
                // Release not reached yet — exit silently.
                return;
            }

            // Brief wait on login so desktop & audio are initialized.
            Thread.Sleep(2000);
            RunReleaseSequence(false);
        }

        private static void RunReleaseSequence(bool isTest)
        {
            if (!isTest)
            {
                MarkTriggered();
                UninstallAutostart();
            }

            string videoPath = ExtractEmbeddedVideo();
            if (!string.IsNullOrEmpty(videoPath) && File.Exists(videoPath))
            {
                PlayFullscreenWpf(videoPath);
            }

            DetectedLauncher launcher = DetectLauncher();
            if (launcher != null)
            {
                Console.WriteLine("Starte Launcher: " + launcher.Describe());
                try
                {
                    launcher.Launch();
                }
                catch (Exception ex)
                {
                    Console.Error.WriteLine("Fehler beim Starten: " + ex.Message);
                    if (isTest)
                    {
                        MessageBox.Show(
                            "Fehler beim Starten von " + launcher.Label + ":\n" + ex.Message,
                            "Silver Palace Release Launcher",
                            MessageBoxButton.OK,
                            MessageBoxImage.Warning
                        );
                    }
                }
            }
            else
            {
                string msg = "Kein Silver Palace Launcher und kein Epic Games Launcher gefunden.\n" +
                             "Bitte installiere den Silver Palace Launcher (offizielle Website) oder Epic Games.";
                Console.Error.WriteLine(msg);
                if (isTest)
                {
                    MessageBox.Show(msg, "Silver Palace Release Launcher", MessageBoxButton.OK, MessageBoxImage.Information);
                }
            }
        }

        private static string ExtractEmbeddedVideo()
        {
            try
            {
                Directory.CreateDirectory(StateDir);
                string dst = Path.Combine(StateDir, VideoResourceName);
                Assembly asm = Assembly.GetExecutingAssembly();
                using (Stream stream = asm.GetManifestResourceStream(VideoResourceName))
                {
                    if (stream == null)
                    {
                        return null;
                    }
                    bool needsWrite = !File.Exists(dst) || new FileInfo(dst).Length != stream.Length;
                    if (needsWrite)
                    {
                        using (FileStream fs = File.Create(dst))
                        {
                            stream.CopyTo(fs);
                        }
                    }
                }
                return dst;
            }
            catch (Exception ex)
            {
                Console.Error.WriteLine("[Video] Extraktion fehlgeschlagen: " + ex.Message);
                return null;
            }
        }

        private static void PlayFullscreenWpf(string videoPath)
        {
            try
            {
                Window window = new Window
                {
                    WindowStyle = WindowStyle.None,
                    ResizeMode = ResizeMode.NoResize,
                    WindowState = WindowState.Maximized,
                    Topmost = true,
                    Background = Brushes.Black,
                    Cursor = Cursors.None,
                    ShowInTaskbar = false,
                    Title = "Silver Palace"
                };

                Grid grid = new Grid { Background = Brushes.Black };

                MediaElement media = new MediaElement
                {
                    Source = new Uri(videoPath, UriKind.Absolute),
                    LoadedBehavior = MediaState.Manual,
                    UnloadedBehavior = MediaState.Stop,
                    Stretch = Stretch.Uniform,
                    Volume = 1.0
                };

                DispatcherTimer safetyTimer = new DispatcherTimer
                {
                    Interval = TimeSpan.FromSeconds(20)
                };
                safetyTimer.Tick += (s, e) =>
                {
                    safetyTimer.Stop();
                    try { window.Close(); } catch { }
                };

                media.MediaEnded += (s, e) =>
                {
                    safetyTimer.Stop();
                    try { window.Close(); } catch { }
                };
                media.MediaFailed += (s, e) =>
                {
                    safetyTimer.Stop();
                    try { window.Close(); } catch { }
                };

                window.KeyDown += (s, e) =>
                {
                    if (e.Key == Key.Escape || e.Key == Key.Space || e.Key == Key.Enter)
                    {
                        safetyTimer.Stop();
                        try { window.Close(); } catch { }
                    }
                };
                window.MouseLeftButtonDown += (s, e) =>
                {
                    safetyTimer.Stop();
                    try { window.Close(); } catch { }
                };
                window.Loaded += (s, e) =>
                {
                    window.Activate();
                    window.Focus();
                    safetyTimer.Start();
                    media.Play();
                };

                grid.Children.Add(media);
                window.Content = grid;
                window.ShowDialog();
            }
            catch (Exception ex)
            {
                Console.Error.WriteLine("[Video] WPF Wiedergabe fehlgeschlagen: " + ex.Message);
            }
        }

        private static int CmdInstall(bool guiPopup)
        {
            try
            {
                string installed = InstallAutostart();
                string summary = BuildStatusSummary(installed);
                Console.WriteLine(summary);
                if (guiPopup)
                {
                    MessageBox.Show(summary, "Silver Palace Release Launcher — Bereit!", MessageBoxButton.OK, MessageBoxImage.Information);
                }
                return 0;
            }
            catch (Exception ex)
            {
                string msg = "Autostart-Installation fehlgeschlagen: " + ex.Message;
                Console.Error.WriteLine(msg);
                if (guiPopup)
                {
                    MessageBox.Show(msg, "Silver Palace Release Launcher — Fehler", MessageBoxButton.OK, MessageBoxImage.Error);
                }
                return 1;
            }
        }

        private static void CmdUninstall()
        {
            UninstallAutostart();
            ResetTriggered();
            Console.WriteLine("Silver Palace Release Launcher Autostart wurde entfernt.");
        }

        private static void CmdStatus(bool guiPopup)
        {
            string summary = BuildStatusSummary(null);
            Console.WriteLine(summary);
            if (guiPopup)
            {
                MessageBox.Show(summary, "Silver Palace Release Launcher — Status", MessageBoxButton.OK, MessageBoxImage.Information);
            }
        }

        private static void CmdDetect()
        {
            DetectedLauncher found = DetectLauncher();
            if (found != null)
            {
                Console.WriteLine("Erkannter Launcher: " + found.Describe());
            }
            else
            {
                Console.WriteLine("Kein Silver Palace Launcher oder Epic Games Launcher gefunden.");
            }
        }

        private static string BuildStatusSummary(string justInstalledPath)
        {
            DateTime now = DateTime.UtcNow;
            string countdown;
            if (now < ReleaseTimeUtc)
            {
                TimeSpan diff = ReleaseTimeUtc - now;
                countdown = string.Format("Noch {0} Tage, {1} Std., {2} Min. bis Release", diff.Days, diff.Hours, diff.Minutes);
            }
            else
            {
                countdown = "Release-Zeitpunkt erreicht!";
            }

            DetectedLauncher found = DetectLauncher();
            string launcherStr = found != null
                ? found.Describe()
                : "Noch nicht gefunden (wird am Release-Tag automatisch erneut gesucht)";

            StringBuilder sb = new StringBuilder();
            if (!string.IsNullOrEmpty(justInstalledPath))
            {
                sb.AppendLine("Autostart erfolgreich eingerichtet!");
                sb.AppendLine("Installiert unter: " + justInstalledPath);
                sb.AppendLine();
            }
            sb.AppendLine("Silver Palace Global Release:");
            sb.AppendLine("• 14. Dezember 2026 um 04:00 Uhr MEZ (11:00 UTC+8 / 03:00 UTC)");
            sb.AppendLine("• Status: " + countdown);
            sb.AppendLine("• Autostart aktiv: " + (IsAutostartInstalled() ? "Ja" : "Nein"));
            sb.AppendLine("• Bereits abgespielt: " + (IsTriggered() ? "Ja" : "Nein"));
            sb.AppendLine("• Erkannter Launcher: " + launcherStr);
            sb.AppendLine();
            sb.Append("Tipp: Zum sofortigen Testen starte das Programm mit '--test'.");
            return sb.ToString();
        }

        private static void PrintHelp()
        {
            Console.WriteLine("Silver Palace Release Launcher");
            Console.WriteLine("Release: 14.12.2026 04:00 MEZ (11:00 UTC+8 / 03:00 UTC)");
            Console.WriteLine();
            Console.WriteLine("Optionen:");
            Console.WriteLine("  --install     Installiert das Programm & aktiviert Autostart");
            Console.WriteLine("  --uninstall   Entfernt Autostart");
            Console.WriteLine("  --status      Zeigt Countdown, Autostart-Status & erkannten Launcher");
            Console.WriteLine("  --detect      Prueft, ob Silver Palace / Epic Games installiert ist");
            Console.WriteLine("  --test        Spielt das Intro jetzt Fullscreen ab & startet den Launcher");
            Console.WriteLine("  --reset       Setzt den 'bereits abgespielt'-Status zurueck");
            Console.WriteLine("  --autostart   Stiller Boot-Modus (wird automatisch beim PC-Start genutzt)");
        }

        // =====================================================================
        // LAUNCHER DETECTION (Standalone Silver Palace + Epic Games)
        // =====================================================================
        private sealed class DetectedLauncher
        {
            public string Label;
            public string Target;
            public string WorkingDir;

            public string Describe()
            {
                return Label + " (" + Target + ")";
            }

            public void Launch()
            {
                ProcessStartInfo psi = new ProcessStartInfo
                {
                    FileName = Target,
                    UseShellExecute = true
                };
                if (!string.IsNullOrEmpty(WorkingDir) && Directory.Exists(WorkingDir))
                {
                    psi.WorkingDirectory = WorkingDir;
                }
                Process.Start(psi);
            }
        }

        private static DetectedLauncher DetectLauncher()
        {
            DetectedLauncher found;

            // 1. Standalone Silver Palace Launcher via Registry
            found = DetectStandaloneFromRegistry();
            if (found != null) return found;

            // 2. Standalone Silver Palace Launcher via common install directories
            found = DetectStandaloneFromCommonDirs();
            if (found != null) return found;

            // 3. Epic Games Store Silver Palace manifest -> instant deep-link launch
            found = DetectEpicManifest();
            if (found != null) return found;

            // 4. Start Menu / Desktop shortcuts
            found = DetectShortcut();
            if (found != null) return found;

            // 5. Fallback: Bare Epic Games Launcher
            found = DetectEpicLauncherFallback();
            if (found != null) return found;

            return null;
        }

        private static DetectedLauncher DetectStandaloneFromRegistry()
        {
            var roots = new[]
            {
                new { Hive = Registry.LocalMachine, Sub = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" },
                new { Hive = Registry.LocalMachine, Sub = @"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall" },
                new { Hive = Registry.CurrentUser,  Sub = @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" }
            };

            foreach (var root in roots)
            {
                try
                {
                    using (RegistryKey baseKey = root.Hive.OpenSubKey(root.Sub))
                    {
                        if (baseKey == null) continue;
                        foreach (string subName in baseKey.GetSubKeyNames())
                        {
                            using (RegistryKey appKey = baseKey.OpenSubKey(subName))
                            {
                                if (appKey == null) continue;
                                string displayName = appKey.GetValue("DisplayName") as string ?? "";
                                if (!ContainsSilverPalace(displayName)) continue;

                                string installLoc = (appKey.GetValue("InstallLocation") as string ?? "").Trim().Trim('"');
                                if (!string.IsNullOrEmpty(installLoc) && Directory.Exists(installLoc))
                                {
                                    string exe = FindSilverPalaceExeInDir(installLoc);
                                    if (exe != null)
                                    {
                                        return new DetectedLauncher
                                        {
                                            Label = "Silver Palace Standalone Launcher",
                                            Target = exe,
                                            WorkingDir = Path.GetDirectoryName(exe)
                                        };
                                    }
                                }

                                string displayIcon = (appKey.GetValue("DisplayIcon") as string ?? "").Split(',')[0].Trim().Trim('"');
                                if (File.Exists(displayIcon) && displayIcon.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                                {
                                    return new DetectedLauncher
                                    {
                                        Label = "Silver Palace Standalone Launcher",
                                        Target = displayIcon,
                                        WorkingDir = Path.GetDirectoryName(displayIcon)
                                    };
                                }
                            }
                        }
                    }
                }
                catch { }
            }
            return null;
        }

        private static DetectedLauncher DetectStandaloneFromCommonDirs()
        {
            string[] relPaths =
            {
                @"Program Files\SilverPalaceLauncherGlobal",
                @"Program Files\SilverPalaceGamesGlobal\Silver Palace",
                @"Program Files\SilverPalaceGamesGlobal",
                @"Program Files\Silver Palace",
                @"Program Files\SilverPalace",
                @"Program Files (x86)\SilverPalaceGamesGlobal\Silver Palace",
                @"Program Files (x86)\Silver Palace",
                @"SilverPalaceGamesGlobal\Silver Palace",
                @"SilverPalaceGamesGlobal",
                @"Games\Silver Palace",
                @"Games\SilverPalace",
                @"Silver Palace"
            };

            foreach (DriveInfo drive in DriveInfo.GetDrives())
            {
                if (drive.DriveType != DriveType.Fixed || !drive.IsReady) continue;
                foreach (string rel in relPaths)
                {
                    string dir = Path.Combine(drive.Name, rel);
                    if (!Directory.Exists(dir)) continue;
                    string exe = FindSilverPalaceExeInDir(dir);
                    if (exe != null)
                    {
                        return new DetectedLauncher
                        {
                            Label = "Silver Palace Standalone Launcher",
                            Target = exe,
                            WorkingDir = Path.GetDirectoryName(exe)
                        };
                    }
                }
            }
            return null;
        }

        private static string FindSilverPalaceExeInDir(string dir)
        {
            string[] preferred =
            {
                "launcher.exe",
                "Launcher.exe",
                "SilverPalaceLauncher.exe",
                "Silver Palace Launcher.exe",
                "SilverPalace.exe",
                "Silver Palace.exe",
                "ElementaLauncher.exe",
                @"SilverPalace\Binaries\Win64\SilverPalaceClient.exe",
                @"SilverPalace\Binaries\Win64\SilverPalace.exe"
            };

            foreach (string name in preferred)
            {
                string candidate = Path.Combine(dir, name);
                if (File.Exists(candidate)) return candidate;
            }

            try
            {
                string fallback = null;
                foreach (string file in Directory.GetFiles(dir, "*.exe"))
                {
                    string low = Path.GetFileName(file).ToLowerInvariant();
                    if (low.Contains("unins") || low.Contains("crash") || low.Contains("setup")) continue;
                    if (low.Contains("launcher")) return file;
                    if (low.Contains("silver") && fallback == null) fallback = file;
                }
                return fallback;
            }
            catch
            {
                return null;
            }
        }

        private static DetectedLauncher DetectEpicManifest()
        {
            string manifestDir = @"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests";
            if (!Directory.Exists(manifestDir)) return null;

            try
            {
                foreach (string file in Directory.GetFiles(manifestDir, "*.item"))
                {
                    string content = File.ReadAllText(file, Encoding.UTF8);
                    string displayName = ExtractJsonString(content, "DisplayName") ?? "";
                    string appName = ExtractJsonString(content, "AppName") ?? "";
                    string installLoc = ExtractJsonString(content, "InstallLocation") ?? "";

                    if (!ContainsSilverPalace(displayName) && !ContainsSilverPalace(appName) && !ContainsSilverPalace(installLoc))
                    {
                        continue;
                    }

                    string ns = ExtractJsonString(content, "CatalogNamespace") ?? "";
                    string itemId = ExtractJsonString(content, "CatalogItemId") ?? "";

                    if (!string.IsNullOrEmpty(ns) && !string.IsNullOrEmpty(itemId) && !string.IsNullOrEmpty(appName))
                    {
                        return new DetectedLauncher
                        {
                            Label = "Epic Games — " + (string.IsNullOrEmpty(displayName) ? "Silver Palace" : displayName),
                            Target = "com.epicgames.launcher://apps/" + ns + "%3A" + itemId + "%3A" + appName + "?action=launch&silent=true"
                        };
                    }

                    if (!string.IsNullOrEmpty(appName))
                    {
                        return new DetectedLauncher
                        {
                            Label = "Epic Games — Silver Palace",
                            Target = "com.epicgames.launcher://apps/" + appName + "?action=launch&silent=true"
                        };
                    }

                    string launchExe = ExtractJsonString(content, "LaunchExecutable") ?? "";
                    if (!string.IsNullOrEmpty(installLoc) && !string.IsNullOrEmpty(launchExe))
                    {
                        string full = Path.Combine(installLoc, launchExe);
                        if (File.Exists(full))
                        {
                            return new DetectedLauncher
                            {
                                Label = "Epic Games — Silver Palace (Direct)",
                                Target = full,
                                WorkingDir = installLoc
                            };
                        }
                    }
                }
            }
            catch { }

            return null;
        }

        private static DetectedLauncher DetectShortcut()
        {
            var dirs = new List<string>
            {
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Start Menu\Programs"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), @"Microsoft\Windows\Start Menu\Programs"),
                Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
                Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory)
            };

            foreach (string dir in dirs)
            {
                if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) continue;
                string shortcut = SearchShortcutRecursive(dir, 0);
                if (shortcut != null)
                {
                    return new DetectedLauncher
                    {
                        Label = "Silver Palace Verknuepfung",
                        Target = shortcut
                    };
                }
            }
            return null;
        }

        private static string SearchShortcutRecursive(string dir, int depth)
        {
            if (depth > 3) return null;
            try
            {
                foreach (string file in Directory.GetFiles(dir))
                {
                    string ext = Path.GetExtension(file).ToLowerInvariant();
                    if (ext != ".lnk" && ext != ".url") continue;
                    string name = Path.GetFileName(file);
                    if (ContainsSilverPalace(name) && !name.ToLowerInvariant().Contains("unins"))
                    {
                        return file;
                    }
                }
                foreach (string sub in Directory.GetDirectories(dir))
                {
                    string found = SearchShortcutRecursive(sub, depth + 1);
                    if (found != null) return found;
                }
            }
            catch { }
            return null;
        }

        private static DetectedLauncher DetectEpicLauncherFallback()
        {
            string[] candidates =
            {
                @"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
                @"C:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe",
                @"C:\Program Files\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
                @"D:\Program Files (x86)\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
                @"D:\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"
            };
            foreach (string path in candidates)
            {
                if (File.Exists(path))
                {
                    return new DetectedLauncher
                    {
                        Label = "Epic Games Launcher",
                        Target = path,
                        WorkingDir = Path.GetDirectoryName(path)
                    };
                }
            }
            return null;
        }

        private static bool ContainsSilverPalace(string text)
        {
            if (string.IsNullOrEmpty(text)) return false;
            string low = text.ToLowerInvariant();
            return low.Contains("silver palace") ||
                   low.Contains("silverpalace") ||
                   low.Contains("silver-palace") ||
                   low.Contains("silver_palace");
        }

        private static string ExtractJsonString(string json, string key)
        {
            Match m = Regex.Match(json, "\"" + Regex.Escape(key) + "\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");
            if (!m.Success) return null;
            return Regex.Unescape(m.Groups[1].Value);
        }
    }
}
