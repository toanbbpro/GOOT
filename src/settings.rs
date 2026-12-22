use base64::{engine::general_purpose::STANDARD as B64, Engine};
use sha2::{Digest, Sha256};
use winreg::enums::*;
use winreg::RegKey;

use crate::power::PowerAction;

const SETTINGS_KEY: &str = r"SOFTWARE\GOOT\Settings";
const RUN_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "GOOT";

#[derive(Debug, Clone)]
pub struct AppSettings {
    pub weekly_hour: u32,
    pub weekly_minute: u32,
    pub weekly_days: [bool; 7],
    pub is_weekly_active: bool,
    pub use_password: bool,
    pub password_hash: String,
    pub is_english: bool,
    pub dark_mode: bool,
    pub start_hidden: bool,
    pub action: PowerAction,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            weekly_hour: 22,
            weekly_minute: 0,
            weekly_days: [false; 7],
            is_weekly_active: false,
            use_password: false,
            password_hash: String::new(),
            is_english: false,
            dark_mode: true,
            start_hidden: false,
            action: PowerAction::Shutdown,
        }
    }
}

pub fn load() -> AppSettings {
    let mut s = AppSettings::default();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey(SETTINGS_KEY) else {
        return s;
    };

    if let Ok(h) = key.get_value::<u32, _>("WeeklyHour") {
        s.weekly_hour = h.min(23);
    }
    if let Ok(m) = key.get_value::<u32, _>("WeeklyMinute") {
        s.weekly_minute = m.min(59);
    }
    if let Ok(days_str) = key.get_value::<String, _>("WeeklyDays") {
        for part in days_str.split(',').filter(|p| !p.is_empty()) {
            if let Ok(idx) = part.trim().parse::<usize>()
                && idx < 7
            {
                s.weekly_days[idx] = true;
            }
        }
    }
    s.is_weekly_active = key.get_value::<u32, _>("IsWeeklyActive").unwrap_or(0) != 0;
    s.use_password = key.get_value::<u32, _>("UsePassword").unwrap_or(0) != 0;
    s.password_hash = key.get_value::<String, _>("PasswordHash").unwrap_or_default();
    s.is_english = key.get_value::<u32, _>("IsEnglish").unwrap_or(0) != 0;
    s.dark_mode = key.get_value::<u32, _>("DarkMode").map(|v| v != 0).unwrap_or(true);
    s.start_hidden = key.get_value::<u32, _>("StartHidden").unwrap_or(0) != 0;
    s.action = PowerAction::from_u32(key.get_value::<u32, _>("Action").unwrap_or(0));
    s
}

pub fn save(s: &AppSettings) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok((key, _)) = hkcu.create_subkey(SETTINGS_KEY) else {
        return;
    };

    let _ = key.set_value("WeeklyHour", &s.weekly_hour);
    let _ = key.set_value("WeeklyMinute", &s.weekly_minute);
    let days: Vec<String> = s
        .weekly_days
        .iter()
        .enumerate()
        .filter_map(|(i, &on)| on.then(|| i.to_string()))
        .collect();
    let _ = key.set_value("WeeklyDays", &days.join(","));
    let _ = key.set_value("IsWeeklyActive", &u32::from(s.is_weekly_active));
    let _ = key.set_value("UsePassword", &u32::from(s.use_password));
    let _ = key.set_value("PasswordHash", &s.password_hash);
    let _ = key.set_value("IsEnglish", &u32::from(s.is_english));
    let _ = key.set_value("DarkMode", &u32::from(s.dark_mode));
    let _ = key.set_value("StartHidden", &u32::from(s.start_hidden));
    let _ = key.set_value("Action", &(s.action as u32));
    let _ = key.delete_value("Password"); // purge legacy v1.3.x plaintext value
}

/// Format: `Base64(16-byte salt):Base64(SHA256(salt || password))`
/// Matches v1.4.x format so existing passwords stay valid.
pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    let _ = getrandom::getrandom(&mut salt);
    let digest = sha256_salted(&salt, password);
    format!("{}:{}", B64.encode(salt), B64.encode(digest))
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    let Some((salt_b64, hash_b64)) = stored_hash.split_once(':') else {
        return false;
    };
    let (Ok(salt), Ok(expected)) = (B64.decode(salt_b64), B64.decode(hash_b64)) else {
        return false;
    };
    let actual = sha256_salted(&salt, password);
    if actual.len() != expected.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in actual.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn sha256_salted(salt: &[u8], password: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(password.as_bytes());
    hasher.finalize().into()
}

pub fn is_startup_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>(RUN_NAME))
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

pub fn set_startup(enable: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
    if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let quoted = format!("\"{}\"", exe.display());
        key.set_value(RUN_NAME, &quoted).map_err(|e| e.to_string())
    } else {
        let _ = key.delete_value(RUN_NAME);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify() {
        let hash = hash_password("secret123");
        assert!(verify_password("secret123", &hash));
        assert!(!verify_password("wrong", &hash));
        assert!(!verify_password("secret123", "malformed"));
    }
}
