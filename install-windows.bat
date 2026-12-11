@echo off
setlocal
set "EXE=%~dp0silver-palace-launcher.exe"

if not exist "%EXE%" (
    echo Kompiliere silver-palace-launcher.exe...
    "C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe" ^
        /nologo /optimize+ /target:winexe ^
        /out:"%EXE%" ^
        /resource:"%~dp0assets\Silver-Palace-Intro-Schwarz.mp4",Silver-Palace-Intro-Schwarz.mp4 ^
        /reference:"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF\PresentationFramework.dll" ^
        /reference:"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF\PresentationCore.dll" ^
        /reference:"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF\WindowsBase.dll" ^
        /reference:System.Xaml.dll ^
        "%~dp0windows\SilverPalaceLauncher.cs"
    if errorlevel 1 (
        echo Fehler beim Kompilieren!
        pause
        exit /b 1
    )
)

echo Installiere Silver Palace Release Launcher in den Windows-Autostart...
"%EXE%" --install
echo.
pause
