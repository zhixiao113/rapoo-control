use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize)]
pub struct Application {
    pub name: String,
    pub executable: String,
    pub path: String,
    pub source: String,
    pub icon: String,
    #[serde(default)]
    pub recommended: bool,
    #[serde(default)]
    pub running: bool,
    #[serde(default, rename = "windowTitle")]
    pub window_title: String,
}
#[derive(Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub path: String,
}
#[derive(Serialize, Deserialize)]
pub struct Catalog {
    pub applications: Vec<Application>,
    pub games: Vec<Game>,
    pub warnings: Vec<String>,
}

pub fn choose_programs(owner: usize) -> Result<Vec<Application>, String> {
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::{Foundation::HWND, UI::Controls::Dialogs::*},
    };
    let mut buffer = vec![0u16; 65536];
    let filter: Vec<u16> = "应用程序 (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let title: Vec<u16> = "选择要绑定的应用\0".encode_utf16().collect();
    let mut options = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: HWND(owner as *mut _),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_ALLOWMULTISELECT
            | OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    unsafe {
        if !GetOpenFileNameW(&mut options).as_bool() {
            let code = CommDlgExtendedError();
            return if code.0 == 0 {
                Ok(Vec::new())
            } else {
                Err(format!("无法选择程序：{}", code.0))
            };
        }
    }
    parse_program_selection(&buffer)
}
fn parse_program_selection(buffer: &[u16]) -> Result<Vec<Application>, String> {
    let parts: Vec<_> = buffer
        .split(|c| *c == 0)
        .take_while(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    let Some(first) = parts.first() else {
        return Ok(Vec::new());
    };
    if parts.len() > 33 {
        return Err("一次最多选择32个应用".into());
    }
    let paths = if parts.len() == 1 {
        vec![first.clone()]
    } else {
        parts[1..]
            .iter()
            .map(|name| format!("{first}\\{name}"))
            .collect()
    };
    paths
        .into_iter()
        .map(|path| {
            let path = crate::bindings::normalize_path(&path)?;
            let executable = path.rsplit('\\').next().unwrap().to_owned();
            Ok(Application {
                name: executable.trim_end_matches(".exe").into(),
                executable,
                path,
                source: "manual".into(),
                icon: String::new(),
                recommended: false,
                running: false,
                window_title: String::new(),
            })
        })
        .collect()
}

pub fn catalog() -> Result<Catalog, String> {
    // Fixed, bundled read-only script. Never interpolate UI input into PowerShell.
    let shell = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| r"C:\Windows".into())
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(shell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("applications.ps1"),
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("无法读取应用列表")?;
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        stdout
            .take(8 * 1024 * 1024)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < Duration::from_secs(35) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("读取应用列表超时，请手动选择 EXE 或重试".into());
            }
        }
    };
    let data = reader
        .join()
        .map_err(|_| "读取应用列表失败")?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("读取已安装应用失败，请手动选择 EXE".into());
    }
    serde_json::from_slice(&data).map_err(|e| format!("应用列表格式无效：{e}"))
}

pub fn game_executables(path: &str) -> Result<Vec<Application>, String> {
    let start = Instant::now();
    let root = Path::new(path).canonicalize().map_err(|e| e.to_string())?;
    if !root.is_dir()
        || root
            .parent()
            .and_then(Path::file_name)
            .is_none_or(|name| !name.eq_ignore_ascii_case("common"))
        || root
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .is_none_or(|name| !name.eq_ignore_ascii_case("steamapps"))
    {
        return Err("请选择 Steam 游戏安装目录".into());
    }
    let mut pending = vec![(root.clone(), 0)];
    let mut found = Vec::new();
    let mut visited = 0;
    while let Some((directory, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if start.elapsed() > Duration::from_secs(10) {
                return Err("游戏目录读取超时，请手动选择 EXE".into());
            }
            visited += 1;
            if visited > 30000 {
                return Err("游戏目录过大，请使用手动选择 EXE".into());
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            // Do not follow symlinks or junctions outside the selected game.
            let path = entry.path();
            if entry.metadata().is_ok_and(|m| {
                use std::os::windows::fs::MetadataExt;
                m.file_attributes() & 0x400 != 0
            }) {
                continue;
            }
            if kind.is_dir() && depth < 6 {
                pending.push((path, depth + 1));
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                let executable = entry.file_name().to_string_lossy().to_lowercase();
                found.push(Application {
                    name: executable.clone(),
                    executable,
                    path: path.to_string_lossy().into_owned(),
                    source: "steam".into(),
                    icon: String::new(),
                    recommended: false,
                    running: false,
                    window_title: String::new(),
                });
                if found.len() >= 256 {
                    return Err("游戏程序过多，请使用手动选择 EXE".into());
                }
            }
        }
    }
    // Keep every executable available, but put likely launch targets first.
    // Game binaries are commonly at the install root; helper names identify
    // the installers, launchers, anti-cheat and crash reporters in that folder.
    for app in &mut found {
        let filename = app.executable.to_ascii_lowercase();
        let helper = [
            "anticheat",
            "easyanticheat",
            "eac_",
            "crash",
            "installer",
            "install",
            "uninstall",
            "unins",
            "setup",
            "update",
            "updater",
            "launcher",
            "redistributable",
            "vc_redist",
            "dxsetup",
            "prereq",
            "dedicatedserver",
        ]
        .iter()
        .any(|marker| filename.contains(marker));
        let root_executable = Path::new(&app.path)
            .parent()
            .is_some_and(|parent| parent == root);
        app.recommended = root_executable && !helper;
    }
    found.sort_by(|a, b| {
        b.recommended
            .cmp(&a.recommended)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn program_picker_parses_full_paths_multiselect_cancel_and_invalid_selections() {
        let parse = |text: &str| parse_program_selection(&text.encode_utf16().collect::<Vec<_>>());
        assert!(parse("\0\0").unwrap().is_empty());
        let single = parse("C:\\Apps\\Editor (x64).exe\0\0").unwrap();
        assert_eq!(single[0].path, r"c:\apps\editor (x64).exe");
        let multi = parse("D:\\Games\\My Game\0Game.exe\0Launcher.exe\0\0").unwrap();
        assert_eq!(multi.len(), 2);
        assert_eq!(multi[0].executable, "game.exe");
        assert_eq!(multi[1].path, r"d:\games\my game\launcher.exe");
        for value in [
            "game.exe\0\0",
            "C:\\Apps\\readme.txt\0\0",
            "C:\\Apps\0..\\game.exe\0\0",
        ] {
            assert!(parse(value).is_err());
        }
        let mut many = String::from("C:\\Apps\0");
        for i in 0..32 {
            many.push_str(&format!("app{i}.exe\0"));
        }
        assert_eq!(parse(&format!("{many}\0")).unwrap().len(), 32);
        assert!(parse(&format!("{many}extra.exe\0\0")).is_err());
    }
    #[test]
    fn steam_game_scan_finds_nested_executables_without_launching_and_rejects_other_roots() {
        let temporary =
            std::env::temp_dir().join(format!("rapoo-steam-scan-{}", std::process::id()));
        let root = temporary.join("steamapps/common/Test Game");
        std::fs::create_dir_all(root.join("Binaries/Win64")).unwrap();
        std::fs::write(root.join("Binaries/Win64/TestGame.EXE"), []).unwrap();
        std::fs::write(root.join("readme.txt"), []).unwrap();
        let result = game_executables(root.to_str().unwrap()).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].executable, "testgame.exe");
        assert!(
            !result[0].recommended,
            "a nested executable is not promoted by guessing"
        );
        assert!(game_executables(temporary.to_str().unwrap()).is_err());
        // Only the uniquely named fixture directory created above is removed.
        std::fs::remove_file(root.join("Binaries/Win64/TestGame.EXE")).unwrap();
        std::fs::remove_file(root.join("readme.txt")).unwrap();
        for directory in [
            root.join("Binaries/Win64"),
            root.join("Binaries"),
            root.clone(),
            temporary.join("steamapps/common"),
            temporary.join("steamapps"),
            temporary,
        ] {
            std::fs::remove_dir(directory).unwrap();
        }
    }

    #[test]
    fn steam_root_game_binary_is_recommended_and_helpers_are_grouped_as_other_programs() {
        let temporary =
            std::env::temp_dir().join(format!("rapoo-steam-rank-{}", std::process::id()));
        let root = temporary.join("steamapps/common/Apex Legends");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        for file in [
            "r5apex_dx12.exe",
            "crashmsg.exe",
            "EAInstaller.exe",
            "launcher.exe",
        ] {
            std::fs::write(root.join(file), []).unwrap();
        }
        std::fs::write(root.join("bin/other.exe"), []).unwrap();
        let result = game_executables(root.to_str().unwrap()).unwrap();
        assert_eq!(result[0].executable, "r5apex_dx12.exe");
        assert!(result[0].recommended);
        for helper in [
            "crashmsg.exe",
            "eainstaller.exe",
            "launcher.exe",
            "other.exe",
        ] {
            assert!(result
                .iter()
                .any(|entry| entry.executable == helper && !entry.recommended));
        }
        for file in [
            "r5apex_dx12.exe",
            "crashmsg.exe",
            "EAInstaller.exe",
            "launcher.exe",
        ] {
            std::fs::remove_file(root.join(file)).unwrap();
        }
        std::fs::remove_file(root.join("bin/other.exe")).unwrap();
        std::fs::remove_dir(root.join("bin")).unwrap();
        std::fs::remove_dir(&root).unwrap();
        std::fs::remove_dir(root.parent().unwrap()).unwrap();
        std::fs::remove_dir(root.parent().unwrap().parent().unwrap()).unwrap();
        std::fs::remove_dir(&temporary).unwrap();
    }
}
