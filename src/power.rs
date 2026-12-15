use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PowerAction {
    Shutdown = 0,
    Restart = 1,
    Sleep = 2,
    Hibernate = 3,
    Lock = 4,
    LogOff = 5,
}

impl PowerAction {
    pub const ALL: [PowerAction; 6] = [
        Self::Shutdown,
        Self::Restart,
        Self::Sleep,
        Self::Hibernate,
        Self::Lock,
        Self::LogOff,
    ];

    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Restart,
            2 => Self::Sleep,
            3 => Self::Hibernate,
            4 => Self::Lock,
            5 => Self::LogOff,
            _ => Self::Shutdown,
        }
    }
}

pub fn execute(action: PowerAction) -> Result<(), String> {
    match action {
        PowerAction::Shutdown => run_shutdown("/s /f /t 0"),
        PowerAction::Restart => run_shutdown("/r /f /t 0"),
        PowerAction::Sleep => suspend(false),
        PowerAction::Hibernate => suspend(true),
        PowerAction::Lock => unsafe {
            if windows_sys::Win32::System::Shutdown::LockWorkStation() == 0 {
                Err("LockWorkStation failed".into())
            } else {
                Ok(())
            }
        },
        PowerAction::LogOff => unsafe {
            if windows_sys::Win32::System::Shutdown::ExitWindowsEx(0, 0) == 0 {
                Err("ExitWindowsEx failed".into())
            } else {
                Ok(())
            }
        },
    }
}

fn run_shutdown(args: &str) -> Result<(), String> {
    Command::new("shutdown")
        .args(args.split_whitespace())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn suspend(hibernate: bool) -> Result<(), String> {
    let ok = unsafe {
        windows_sys::Win32::System::Power::SetSuspendState(
            u8::from(hibernate),
            0,
            0,
        )
    };
    if ok == 0 {
        Err("SetSuspendState failed".into())
    } else {
        Ok(())
    }
}

/// Shows a non-blocking Windows balloon notification via PowerShell NotifyIcon.
pub fn show_balloon(title: &str, message: &str) {
    let t = title.replace('\'', "''");
    let m = message.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         $n = New-Object System.Windows.Forms.NotifyIcon; \
         $n.Icon = [System.Drawing.SystemIcons]::Warning; \
         $n.Visible = $true; \
         $n.ShowBalloonTip(5000, '{t}', '{m}', [System.Windows.Forms.ToolTipIcon]::Warning); \
         Start-Sleep -Seconds 6; $n.Dispose()"
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
