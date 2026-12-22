use std::path::PathBuf;
use std::process::Command;

use anyhow::{Result, bail};

const INSTALL_DIR_NAME: &str = "Sara";
const EXE_NAME: &str = "sara.exe";
const REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\SaraBrowser";

pub fn install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("Programs").join(INSTALL_DIR_NAME)
    } else {
        std::env::temp_dir().join("Sara")
    }
}

pub fn installed_exe_path() -> PathBuf {
    install_dir().join(EXE_NAME)
}

pub fn is_installed() -> bool {
    installed_exe_path().exists()
}

pub fn running_from_installed_location() -> bool {
    let Ok(cur) = std::env::current_exe() else {
        return false;
    };
    let target = installed_exe_path();
    cur.eq_ignore_ascii_case(&target)
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case(&self, other: &std::path::Path) -> bool;
}

impl PathEqIgnoreCase for std::path::Path {
    fn eq_ignore_ascii_case(&self, other: &std::path::Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

/// Installs Sara for the current Windows user (no admin rights required):
/// 1. Copies the current `sara.exe` to `%LOCALAPPDATA%\Programs\Sara\sara.exe`.
/// 2. Creates Start Menu & Desktop shortcuts pointing to it.
/// 3. Registers Sara in Windows *Settings → Apps → Installed apps* (`HKCU\...\Uninstall`).
pub fn install_current_user() -> Result<PathBuf> {
    #[cfg(not(target_os = "windows"))]
    {
        bail!("Per-user installer is currently implemented for Windows.");
    }
    #[cfg(target_os = "windows")]
    {
        let current_exe = std::env::current_exe()?;
        let dir = install_dir();
        std::fs::create_dir_all(&dir)?;
        let target_exe = dir.join(EXE_NAME);

        if !current_exe.eq_ignore_ascii_case(&target_exe) {
            std::fs::copy(&current_exe, &target_exe)?;
        }

        // Create Start Menu & Desktop shortcuts via PowerShell WScript.Shell
        let target_str = target_exe.display().to_string().replace('\'', "''");
        let dir_str = dir.display().to_string().replace('\'', "''");
        let ps_shortcuts = format!(
            r#"$ws = New-Object -ComObject WScript.Shell
$startMenu = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
foreach ($lnkPath in @((Join-Path $startMenu 'Sara Browser.lnk'), (Join-Path $desktop 'Sara Browser.lnk'))) {{
  $s = $ws.CreateShortcut($lnkPath)
  $s.TargetPath = '{target_str}'
  $s.WorkingDirectory = '{dir_str}'
  $s.IconLocation = '{target_str},0'
  $s.Description = 'Sara Browser — The Web, Distilled.'
  $s.Save()
}}"#
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_shortcuts])
            .status()?;
        if !status.success() {
            bail!("Failed creating Start Menu / Desktop shortcuts.");
        }

        // Register in Windows Apps & Features (HKCU)
        let uninstall_cmd = format!("\"{}\" --uninstall", target_exe.display());
        let icon_val = format!("{},0", target_exe.display());
        let entries = [
            ("DisplayName", "Sara Browser"),
            ("DisplayVersion", "0.3.0"),
            ("Publisher", "Sara Browser"),
            ("InstallLocation", &dir.display().to_string()),
            ("DisplayIcon", &icon_val),
            ("UninstallString", &uninstall_cmd),
            ("NoModify", "1"),
            ("NoRepair", "1"),
        ];
        for (name, val) in entries {
            let reg_type = if name == "NoModify" || name == "NoRepair" {
                "REG_DWORD"
            } else {
                "REG_SZ"
            };
            let _ = Command::new("reg")
                .args(["add", REG_KEY, "/v", name, "/t", reg_type, "/d", val, "/f"])
                .status();
        }

        Ok(target_exe)
    }
}

/// Uninstalls Sara for the current Windows user:
/// removes shortcuts, removes the HKCU Uninstall registry key, and deletes
/// `%LOCALAPPDATA%\Programs\Sara` (using a detached helper if running from there).
/// Preserves `%LOCALAPPDATA%\sara` user data unless the user deletes it manually.
pub fn uninstall_current_user() -> Result<()> {
    #[cfg(not(target_os = "windows"))]
    {
        bail!("Per-user uninstaller is currently implemented for Windows.");
    }
    #[cfg(target_os = "windows")]
    {
        let dir = install_dir();
        let ps_rm = r#"$startMenu = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
foreach ($p in @((Join-Path $startMenu 'Sara Browser.lnk'), (Join-Path $desktop 'Sara Browser.lnk'))) {
  if (Test-Path $p) { Remove-Item -Force $p }
}"#;
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps_rm])
            .status();

        let _ = Command::new("reg")
            .args(["delete", REG_KEY, "/f"])
            .status();

        if running_from_installed_location() {
            // Schedule deletion shortly after this process exits.
            let dir_str = dir.display().to_string();
            let _ = Command::new("cmd")
                .args([
                    "/C",
                    &format!("timeout /T 2 /NOBREAK >NUL & rmdir /S /Q \"{dir_str}\""),
                ])
                .spawn();
        } else if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }

        Ok(())
    }
}
