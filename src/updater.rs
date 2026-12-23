use serde::Deserialize;
use std::fs::File;
use std::io::copy;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LATEST_API: &str = "https://api.github.com/repos/toanbbpro/GOOT/releases/latest";
const FALLBACK_EXE_URL: &str = "https://github.com/toanbbpro/GOOT/releases/latest/download/GOOT.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn check_for_update(current_version: &str) -> Option<UpdateInfo> {
    let resp = ureq::get(LATEST_API)
        .set("User-Agent", "GOOT-Updater")
        .timeout(Duration::from_secs(10))
        .call()
        .ok()?;
    let release: GhRelease = resp.into_json().ok()?;
    let remote = release.tag_name.trim().trim_start_matches(['v', 'V']);
    if !is_newer(remote, current_version) {
        return None;
    }

    let msi_url = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
        .map(|a| a.browser_download_url.clone());
    let exe_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("GOOT.exe"))
        .map(|a| a.browser_download_url.clone());

    // If installed under Program Files, prefer .msi so msiexec handles UAC + Add/Remove Programs.
    let is_installed = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_ascii_lowercase().contains("program files"))
        .unwrap_or(false);

    let download_url = if is_installed {
        msi_url.or(exe_url).unwrap_or_else(|| FALLBACK_EXE_URL.to_string())
    } else {
        exe_url.or(msi_url).unwrap_or_else(|| FALLBACK_EXE_URL.to_string())
    };

    Some(UpdateInfo {
        version: remote.to_string(),
        download_url,
    })
}

pub fn download_and_apply(download_url: &str) -> bool {
    let Ok(exe_path) = std::env::current_exe() else {
        return false;
    };
    let is_msi = download_url.to_ascii_lowercase().ends_with(".msi");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let ext = if is_msi { "msi" } else { "exe" };
    let temp_path = std::env::temp_dir().join(format!("GOOT_update_{nonce}.{ext}"));

    let ok = (|| -> Result<(), Box<dyn std::error::Error>> {
        let resp = ureq::get(download_url)
            .set("User-Agent", "GOOT-Updater")
            .timeout(Duration::from_secs(60))
            .call()?;
        let mut reader = resp.into_reader();
        let mut out = File::create(&temp_path)?;
        let bytes = copy(&mut reader, &mut out)?;
        if bytes == 0 {
            return Err("empty file".into());
        }
        Ok(())
    })();

    if ok.is_err() {
        let _ = std::fs::remove_file(&temp_path);
        return false;
    }

    let esc = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
    let pid = std::process::id();
    let script = if is_msi {
        format!(
            "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
             $p = Start-Process -FilePath 'msiexec.exe' -ArgumentList '/i','\"{}\"','/passive' -Wait -PassThru; \
             Remove-Item -Force '{}' -ErrorAction SilentlyContinue; \
             if ($p -and ($p.ExitCode -eq 0 -or $p.ExitCode -eq 3010)) {{ \
                 Start-Sleep -Milliseconds 500; \
                 Start-Process -FilePath '{}' -ArgumentList '--show' \
             }}",
            esc(&temp_path),
            esc(&temp_path),
            esc(&exe_path)
        )
    } else {
        format!(
            "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
             for ($i = 0; $i -lt 15; $i++) {{ \
                 try {{ Move-Item -Force '{}' '{}' -ErrorAction Stop; break }} \
                 catch {{ Start-Sleep -Milliseconds 300 }} \
             }}; \
             Start-Process -FilePath '{}' -ArgumentList '--show'",
            esc(&temp_path),
            esc(&exe_path),
            esc(&exe_path)
        )
    };

    if Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_err()
    {
        let _ = std::fs::remove_file(&temp_path);
        return false;
    }
    true
}

fn parse_ver(v: &str) -> [u32; 4] {
    let mut parts = [0u32; 4];
    for (i, p) in v.trim().trim_start_matches(['v', 'V']).split('.').take(4).enumerate() {
        parts[i] = p.parse().unwrap_or(0);
    }
    parts
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    parse_ver(remote) > parse_ver(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("2.0.1", "2.0.0"));
        assert!(!is_newer("2.0.0", "2.0.0.0"));
        assert!(!is_newer("1.4.3", "2.0.0"));
    }
}
