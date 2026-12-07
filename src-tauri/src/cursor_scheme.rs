use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::*,
        UI::WindowsAndMessaging::{
            DestroyCursor, LoadCursorFromFileW, SystemParametersInfoW, SPIF_SENDCHANGE,
            SPI_SETCURSORS,
        },
    },
};

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Value {
    kind: u32,
    bytes: Vec<u8>,
}
pub type Scheme = BTreeMap<String, Option<Value>>;
#[derive(Clone, Serialize, Deserialize)]
struct Journal {
    original: Scheme,
    active_id: Option<String>,
    active: Scheme,
    #[serde(default)]
    confirmed: bool,
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn open() -> Result<Key, String> {
    let mut key = HKEY::default();
    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Cursors"),
            None,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        )
        .ok()
        .map_err(|e| e.to_string())?;
    }
    Ok(Key(key))
}
fn names() -> Vec<&'static str> {
    let mut names: Vec<_> = crate::cursor_package::ROLES
        .iter()
        .map(|(r, _)| *r)
        .collect();
    names.extend(["", "Scheme Source"]);
    names
}
pub fn read() -> Result<Scheme, String> {
    let key = open()?;
    let mut values = Scheme::new();
    for name in names() {
        let n = wide(name);
        let mut len = 0;
        let mut kind = REG_VALUE_TYPE::default();
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(n.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut len),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            values.insert(name.into(), None);
            continue;
        }
        status.ok().map_err(|e| e.to_string())?;
        if len > 65536 {
            return Err("系统指针配置过大".into());
        }
        let mut bytes = vec![0; len as usize];
        unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(n.as_ptr()),
                None,
                Some(&mut kind),
                Some(bytes.as_mut_ptr()),
                Some(&mut len),
            )
            .ok()
            .map_err(|e| e.to_string())?;
        }
        bytes.truncate(len as usize);
        values.insert(
            name.into(),
            Some(Value {
                kind: kind.0,
                bytes,
            }),
        );
    }
    Ok(values)
}
fn write(scheme: &Scheme) -> Result<(), String> {
    let key = open()?;
    for (name, value) in scheme {
        let n = wide(name);
        let status = unsafe {
            match value {
                Some(value) => RegSetValueExW(
                    key.0,
                    PCWSTR(n.as_ptr()),
                    None,
                    REG_VALUE_TYPE(value.kind),
                    Some(&value.bytes),
                ),
                None => {
                    let code = RegDeleteValueW(key.0, PCWSTR(n.as_ptr()));
                    if code == ERROR_FILE_NOT_FOUND {
                        windows::Win32::Foundation::WIN32_ERROR(0)
                    } else {
                        code
                    }
                }
            }
        };
        status.ok().map_err(|e| e.to_string())?;
    }
    if read()? != *scheme {
        return Err("Windows指针配置回读不一致".into());
    }
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE)
            .map_err(|e| format!("Windows未能刷新指针：{e}"))?;
    }
    Ok(())
}
pub fn transaction<F>(before: &Scheme, target: &Scheme, mut apply: F) -> Result<(), String>
where
    F: FnMut(&Scheme) -> Result<(), String>,
{
    if let Err(error) = apply(target) {
        return match apply(before) {
            Ok(()) => Err(error),
            Err(restore) => Err(format!("{error}；恢复原指针失败：{restore}")),
        };
    }
    Ok(())
}
fn journal_path(folder: &Path) -> PathBuf {
    folder.join("cursor-scheme.json")
}
fn load(folder: &Path) -> Result<Option<Journal>, String> {
    let path = journal_path(folder);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 512 * 1024 {
        return Err("指针备份文件过大".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| format!("无法读取原指针备份：{e}"))
}
fn save(folder: &Path, journal: &Journal) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let pending = folder.join("cursor-scheme.pending.json");
    fs::write(
        &pending,
        serde_json::to_vec_pretty(journal).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // ReplaceFile-style atomic replacement, also used for ordinary app settings.
    let target = journal_path(folder);
    let pending_w = wide(&pending.to_string_lossy());
    let target_w = wide(&target.to_string_lossy());
    unsafe {
        windows::Win32::Storage::FileSystem::MoveFileExW(
            PCWSTR(pending_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            windows::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING
                | windows::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn text(s: &str) -> Value {
    Value {
        kind: REG_SZ.0,
        bytes: wide(s).into_iter().flat_map(u16::to_le_bytes).collect(),
    }
}
pub fn active_id(folder: &Path) -> Result<Option<String>, String> {
    let Some(journal) = load(folder)? else {
        return Ok(None);
    };
    if journal.confirmed && journal.active_id.is_some() && read()? == journal.active {
        Ok(journal.active_id)
    } else {
        Ok(None)
    }
}
pub fn enable(folder: &Path, id: &str, files: &BTreeMap<String, PathBuf>) -> Result<(), String> {
    let before = read()?;
    let previous = load(folder)?;
    let original = previous
        .as_ref()
        .filter(|j| j.active_id.is_some() && j.active == before)
        .map_or_else(|| before.clone(), |j| j.original.clone());
    if references_installed(&original, &folder.join(format!("installed-{id}"))) {
        return Err("原方案仍引用此皮肤，请先在 Windows 中选择其他指针方案后重试".into());
    }
    let mut target = original.clone();
    for (role, path) in files {
        let p = wide(&path.to_string_lossy());
        let cursor = unsafe {
            LoadCursorFromFileW(PCWSTR(p.as_ptr()))
                .map_err(|e| format!("无法读取{role}指针：{e}"))?
        };
        unsafe {
            let _ = DestroyCursor(cursor);
        }
        target.insert(role.clone(), Some(text(&path.to_string_lossy())));
    }
    target.insert("".into(), Some(text(&format!("Rapoo Control · {id}"))));
    target.insert(
        "Scheme Source".into(),
        Some(Value {
            kind: REG_DWORD.0,
            bytes: 0u32.to_le_bytes().to_vec(),
        }),
    );
    // Persist recovery information before changing Windows. Active is confirmed by registry comparison.
    let mut journal = Journal {
        original,
        active_id: Some(id.into()),
        active: target.clone(),
        confirmed: false,
    };
    save(folder, &journal)?;
    if let Err(error) = transaction(&before, &target, write) {
        // Retain recovery information if Windows could not be rolled back.
        if read().as_ref().ok() != Some(&before) {
            return Err(error);
        }
        let restore = match previous {
            Some(old) => save(folder, &old),
            None => fs::remove_file(journal_path(folder)).map_err(|e| e.to_string()),
        };
        return Err(match restore {
            Ok(()) => error,
            Err(extra) => format!("{error}；恢复备份失败：{extra}"),
        });
    }
    journal.confirmed = true;
    if let Err(error) = save(folder, &journal) {
        transaction(&target, &before, write)?;
        let restored = match previous {
            Some(old) => save(folder, &old),
            None => fs::remove_file(journal_path(folder)).map_err(|e| e.to_string()),
        };
        return Err(match restored {
            Ok(()) => error,
            Err(extra) => format!("{error}；恢复备份失败：{extra}"),
        });
    }
    Ok(())
}
fn references_installed(scheme: &Scheme, installed: &Path) -> bool {
    scheme.values().flatten().any(|v| {
        if ![REG_SZ.0, REG_EXPAND_SZ.0].contains(&v.kind) || v.bytes.len() % 2 != 0 {
            return false;
        }
        let wide: Vec<_> = v
            .bytes
            .chunks_exact(2)
            .map(|s| u16::from_le_bytes([s[0], s[1]]))
            .take_while(|c| *c != 0)
            .collect();
        let path = PathBuf::from(String::from_utf16_lossy(&wide));
        path.parent().is_some_and(|parent| {
            parent
                .to_string_lossy()
                .eq_ignore_ascii_case(&installed.to_string_lossy())
        })
    })
}
pub fn restore_for_delete(folder: &Path, id: &str) -> Result<(), String> {
    let before = read()?;
    let installed = folder.join(format!("installed-{id}"));
    let Some(mut journal) = load(folder)? else {
        if references_installed(&before, &installed) {
            return Err("系统正在使用此皮肤且缺少原方案备份，无法删除".into());
        }
        return Ok(());
    };
    if journal.active_id.as_deref() != Some(id) {
        if references_installed(&before, &installed)
            || references_installed(&journal.original, &installed)
        {
            return Err("当前或恢复方案仍使用此皮肤，请先切换方案后删除".into());
        }
        return Ok(());
    }
    // If the user selected another Windows scheme outside this app, leave it in place.
    if references_installed(&journal.original, &installed) {
        return Err("原方案仍引用此皮肤，无法安全删除".into());
    }
    let references_skin = references_installed(&before, &installed);
    if before == journal.active || references_skin {
        transaction(&before, &journal.original, write)?;
    }
    journal.active_id = None;
    journal.active.clear();
    journal.confirmed = false;
    if let Err(e) = save(folder, &journal) {
        transaction(&journal.original, &before, write)?;
        return Err(e);
    }
    Ok(())
}
/// 取消启用：恢复启用前的指针方案，保留已安装的皮肤文件，可随时重新启用。
pub fn disable(folder: &Path, id: &str) -> Result<(), String> {
    restore_for_delete(folder, id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_paths_into_selected_installation_count_as_references() {
        let folder = Path::new(r"C:\Themes\installed-a");
        let mut scheme = Scheme::from([("Pin".into(), Some(text(r"C:\Windows\Cursors\pin.cur")))]);
        assert!(!references_installed(&scheme, folder));
        scheme.insert(
            "Arrow".into(),
            Some(text(r"c:\themes\installed-A\Arrow.cur")),
        );
        assert!(references_installed(&scheme, folder));
        assert!(!references_installed(
            &scheme,
            Path::new(r"C:\Themes\installed-b")
        ));
    }
    #[test]
    fn failure_restores_original_and_reports_failed_rollback() {
        let before = Scheme::from([("Arrow".into(), Some(text("before")))]);
        let after = Scheme::from([("Arrow".into(), Some(text("after")))]);
        let mut applied = Vec::new();
        assert!(transaction(&before, &after, |s| {
            applied.push(s.clone());
            if s == &after {
                Err("refresh failed".into())
            } else {
                Ok(())
            }
        })
        .is_err());
        assert_eq!(applied, vec![after.clone(), before.clone()]);
        assert!(transaction(&before, &after, |_| Err("failure".into()))
            .unwrap_err()
            .contains("恢复原指针失败"));
    }
}
