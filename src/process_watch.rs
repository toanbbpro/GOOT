use std::collections::BTreeSet;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

pub fn list_running_processes() -> Vec<String> {
    let mut names = BTreeSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Vec::new();
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let raw = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let clean = raw.strip_suffix(".exe").or_else(|| raw.strip_suffix(".EXE")).unwrap_or(&raw);
                if !clean.is_empty() {
                    names.insert(clean.to_string());
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    let mut sorted: Vec<String> = names.into_iter().collect();
    sorted.sort_by_key(|a| a.to_ascii_lowercase());
    sorted
}

pub fn is_process_running(target_name: &str) -> bool {
    let needle = target_name
        .trim()
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE");
    if needle.is_empty() {
        return false;
    }
    list_running_processes()
        .iter()
        .any(|p| p.eq_ignore_ascii_case(needle))
}
