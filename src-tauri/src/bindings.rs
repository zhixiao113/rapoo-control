// Identify the executable itself, never its containing game directory: the
// game may live beneath a folder also named "launcher".
pub fn is_launcher(process: &str) -> bool {
    let name = process.to_lowercase();
    name.contains("launcher")
        || name.contains("启动器")
        || [
            "steam.exe",
            "wegame.exe",
            "tgp.exe",
            "eadesktop.exe",
            "origin.exe",
            "battle.net.exe",
            "battlenet.exe",
            "ubisoftconnect.exe",
            "upc.exe",
            "hoyoplay.exe",
            "bootstrapper-v2.exe",
        ]
        .contains(&name.as_str())
}

pub fn normalize_process(value: &str) -> Result<String, String> {
    let name = value.trim().to_lowercase();
    if name.encode_utf16().count() > 200
        || name.len() <= 4
        || !name.ends_with(".exe")
        || value
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return Err("程序文件名无效".into());
    }
    Ok(name)
}

pub fn normalize_path(value: &str) -> Result<String, String> {
    if value.chars().any(char::is_control) {
        return Err("应用路径无效".into());
    }
    let replaced = value.trim().replace('/', "\\");
    let raw = replaced
        .strip_prefix(r"\\?\")
        .unwrap_or(&replaced)
        .to_lowercase();
    let mut path = String::new();
    for c in raw.chars() {
        if c != '\\' || !path.ends_with('\\') {
            path.push(c);
        }
    }
    let bytes = path.as_bytes();
    if path.encode_utf16().count() > 2048
        || bytes.len() < 4
        || !bytes[0].is_ascii_lowercase()
        || bytes[1..3] != *b":\\"
        || path[2..].contains(':')
        || path
            .chars()
            .any(|c| c.is_control() || "<>\"|?*".contains(c))
    {
        return Err("请选择本机完整的EXE路径".into());
    }
    if path[3..]
        .split('\\')
        .any(|part| part.is_empty() || part == "." || part == ".." || part.ends_with(['.', ' ']))
    {
        return Err("应用路径无效".into());
    }
    normalize_process(path.rsplit('\\').next().unwrap())?;
    Ok(path)
}

pub fn scopes_overlap(left: &[String], right: &[String]) -> bool {
    left.is_empty() || right.is_empty() || left.iter().any(|path| right.contains(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_names_do_not_classify_games_or_ordinary_apps() {
        for name in [
            "DELTA_FORCE_LAUNCHER.EXE",
            "launcher.exe",
            "steam.exe",
            "wegame.exe",
            "hoyoplay.exe",
            "启动器.exe",
        ] {
            assert!(is_launcher(name), "{name}");
        }
        for name in [
            "game.exe",
            "deltaforceclient-win64-shipping.exe",
            "notepad.exe",
            "chrome.exe",
        ] {
            assert!(!is_launcher(name), "{name}");
        }
    }
    #[test]
    fn windows_paths_are_normalized_without_accessing_or_running_the_executable() {
        assert_eq!(
            normalize_path(r"\\?\D:\Games\A (x64)\Game.exe").unwrap(),
            r"d:\games\a (x64)\game.exe"
        );
        assert_eq!(
            normalize_path("C:/Apps//游戏/Game.EXE").unwrap(),
            "c:\\apps\\游戏\\game.exe"
        );
        for value in [
            r"C:\Apps\..\game.exe",
            r"\\server\game.exe",
            r"C:\game.exe:stream",
            "game.exe",
            r"C:\dir.\game.exe",
            "C:\\game.exe\n",
        ] {
            assert!(normalize_path(value).is_err(), "{value}");
        }
        assert!(normalize_process("Game (x64)+.exe").is_ok());
        assert!(normalize_process("foo;bar.exe").is_ok());
    }
    #[test]
    fn disjoint_installations_do_not_overlap_but_legacy_name_rules_do() {
        let a = vec![r"c:\a\game.exe".into()];
        let b = vec![r"d:\b\game.exe".into()];
        assert!(!scopes_overlap(&a, &b));
        assert!(scopes_overlap(&a, &a));
        assert!(scopes_overlap(&[], &b));
    }
}
