//! Bounded ZIP reader for upstream cursor packages. Never executes INF or scripts.
use flate2::read::DeflateDecoder;
use std::{collections::BTreeMap, io::Read};

pub const ROLES: [(&str, &str); 17] = [
    ("Arrow", "pointer"),
    ("Help", "help"),
    ("AppStarting", "work"),
    ("Wait", "busy"),
    ("Crosshair", "cross"),
    ("IBeam", "text"),
    ("NWPen", "handwriting"),
    ("No", "unavailable"),
    ("SizeNS", "vert"),
    ("SizeWE", "horz"),
    ("SizeNWSE", "dgn1"),
    ("SizeNESW", "dgn2"),
    ("SizeAll", "move"),
    ("UpArrow", "alternate"),
    ("Hand", "link"),
    ("Pin", "pin"),
    ("Person", "person"),
];
struct Entry {
    name: String,
    method: u16,
    crc: u32,
    compressed: usize,
    size: usize,
    offset: usize,
}
fn u16_at(b: &[u8], p: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        b.get(p..p + 2).ok_or("ZIP目录截断")?.try_into().unwrap(),
    ))
}
fn u32_at(b: &[u8], p: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        b.get(p..p + 4).ok_or("ZIP目录截断")?.try_into().unwrap(),
    ))
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\0'])
        && !name.starts_with('/')
        && name
            .split('/')
            .filter(|p| !p.is_empty())
            .all(|p| p != "." && p != ".." && !p.ends_with(['.', ' ']))
}
fn entries(b: &[u8]) -> Result<Vec<Entry>, String> {
    if b.len() > 64 * 1024 * 1024 || b.len() < 22 {
        return Err("ZIP大小无效".into());
    }
    let end = (b.len().saturating_sub(65557)..=b.len() - 22)
        .rev()
        .find(|p| {
            u32_at(b, *p).ok() == Some(0x06054b50)
                && u16_at(b, *p + 20).is_ok_and(|n| *p + 22 + n as usize == b.len())
        })
        .ok_or("缺少ZIP目录")?;
    let count = u16_at(b, end + 10)? as usize;
    if count == 0
        || count > 4096
        || u16_at(b, end + 4)? != 0
        || u16_at(b, end + 6)? != 0
        || u16_at(b, end + 8)? as usize != count
    {
        return Err("不支持该ZIP目录格式".into());
    }
    let start = u32_at(b, end + 16)? as usize;
    let length = u32_at(b, end + 12)? as usize;
    if start.checked_add(length) != Some(end) {
        return Err("ZIP目录范围无效".into());
    }
    let mut p = start;
    let mut result = Vec::new();
    let mut expanded = 0usize;
    let mut names = std::collections::HashSet::new();
    for _ in 0..count {
        if u32_at(b, p)? != 0x02014b50 {
            return Err("ZIP目录签名无效".into());
        }
        let flags = u16_at(b, p + 8)?;
        let method = u16_at(b, p + 10)?;
        if flags & 1 != 0 || ![0, 8].contains(&method) || u16_at(b, p + 34)? != 0 {
            return Err("不支持加密或特殊ZIP压缩".into());
        }
        let compressed = u32_at(b, p + 20)? as usize;
        let size = u32_at(b, p + 24)? as usize;
        expanded = expanded.checked_add(size).ok_or("ZIP展开大小无效")?;
        if size > 8 * 1024 * 1024 || expanded > 256 * 1024 * 1024 {
            return Err("皮肤文件展开后过大".into());
        }
        let name_length = u16_at(b, p + 28)? as usize;
        let extra = u16_at(b, p + 30)? as usize;
        let comment = u16_at(b, p + 32)? as usize;
        let next = p
            .checked_add(46 + name_length + extra + comment)
            .filter(|n| *n <= end)
            .ok_or("ZIP条目越界")?;
        // Some Windows cursor packs use the local system code page for artwork or INF names.
        // Unknown entries are ignored later; known role names remain ASCII and are still validated.
        let name =
            String::from_utf8_lossy(b.get(p + 46..p + 46 + name_length).ok_or("ZIP名称截断")?)
                .into_owned();
        let mode = u32_at(b, p + 38)? >> 16;
        if !valid_name(&name) || mode & 0xf000 == 0xa000 || !names.insert(name.to_lowercase()) {
            return Err("ZIP含不安全或重复路径".into());
        }
        let offset = u32_at(b, p + 42)? as usize;
        if offset >= start {
            return Err("ZIP数据位置无效".into());
        }
        result.push(Entry {
            name,
            method,
            crc: u32_at(b, p + 16)?,
            compressed,
            size,
            offset,
        });
        p = next;
    }
    if p != end {
        return Err("ZIP目录长度不一致".into());
    }
    Ok(result)
}
fn unpack(b: &[u8], e: &Entry) -> Result<Vec<u8>, String> {
    if u32_at(b, e.offset)? != 0x04034b50 || u16_at(b, e.offset + 8)? != e.method {
        return Err("ZIP本地条目无效".into());
    }
    let start = e
        .offset
        .checked_add(30 + u16_at(b, e.offset + 26)? as usize + u16_at(b, e.offset + 28)? as usize)
        .ok_or("ZIP数据越界")?;
    let data = b
        .get(start..start.checked_add(e.compressed).ok_or("ZIP数据越界")?)
        .ok_or("ZIP数据截断")?;
    let output = if e.method == 0 {
        data.to_vec()
    } else {
        let mut out = Vec::new();
        DeflateDecoder::new(data)
            .take(e.size as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        out
    };
    if output.len() != e.size || crc32fast::hash(&output) != e.crc {
        return Err("ZIP文件校验失败".into());
    }
    Ok(output)
}
pub(crate) fn cursor_signature(b: &[u8], ext: &str) -> bool {
    if ext == "cur" {
        b.len() >= 6 && b[..4] == [0, 0, 2, 0] && u16::from_le_bytes([b[4], b[5]]) > 0
    } else {
        b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"ACON"
    }
}
/// 把导入的指针文件名（不含扩展名）映射到指针角色：先按 Windows 角色名精确匹配，再按 clickgen 与常见别名匹配。
pub fn match_imported_role(stem: &str) -> Option<&'static str> {
    if let Some((role, _)) = ROLES.iter().find(|(r, _)| r.eq_ignore_ascii_case(stem)) {
        return Some(role);
    }
    let lowered = stem.to_lowercase();
    let canonical = match lowered.as_str() {
        "default" | "normal select" | "normal_select" => "pointer",
        "beam" | "i-beam" => "text",
        "not allowed" | "not_allowed" | "unavailiable" => "unavailable",
        "ns" | "size ns" | "size_ns" | "vertical" => "vert",
        "ew" | "size we" | "size_we" | "horizontal" => "horz",
        "nwse" | "size nwse" | "size_nwse" | "diagonal_1" | "diagonal1" => "dgn1",
        "nesw" | "size nesw" | "size_nesw" | "diagonal_2" | "diagonal2" => "dgn2",
        "pen" => "handwriting",
        "help select" | "help_select" => "help",
        "work" | "working" | "app starting" | "busy_working" => "work",
        "spinner" => "busy",
        "precision select" => "cross",
        "move" | "all" | "size all" | "sizeall" => "move",
        "alternate" | "up arrow" | "uparrow" | "mirrored pointer" => "alternate",
        "link" | "finger" => "link",
        "people" | "user" => "person",
        other => other,
    };
    ROLES
        .iter()
        .find(|(_, file)| *file == canonical)
        .map(|(r, _)| *r)
}
/// Only known cursor role files are extracted to generated names in a new directory.
#[cfg(test)]
pub fn extract_roles(b: &[u8]) -> Result<BTreeMap<String, (String, Vec<u8>)>, String> {
    extract_roles_for(b, "clickgen")
}
/// SamToki 命名约定：编号 → 首选后缀与角色（后缀取自作者各包的通用命名）。
fn samtoki_table() -> [(&'static str, &'static str, &'static str); 15] {
    [
        ("01", "pointer", "Arrow"),
        ("02", "help", "Help"),
        ("03", "pointer with spinner", "AppStarting"),
        ("04", "spinner", "Wait"),
        ("05", "cross", "Crosshair"),
        ("06", "beam", "IBeam"),
        ("07", "pen", "NWPen"),
        ("08", "not allowed", "No"),
        ("09", "ns", "SizeNS"),
        ("10", "ew", "SizeWE"),
        ("11", "nwse", "SizeNWSE"),
        ("12", "nesw", "SizeNESW"),
        ("13", "hand", "SizeAll"),
        ("14", "mirrored pointer", "UpArrow"),
        ("15", "finger", "Hand"),
    ]
}
/// 解析 "stmc {主题} NN {后缀}"（括号变体一律排除）；主题名里的越界两位数（如 45-Degree）会被跳过。
fn samtoki_key(stem: &str) -> Option<(&str, &str)> {
    if !stem.starts_with("stmc ") || stem.contains('(') {
        return None;
    }
    let b = stem.as_bytes();
    let mut i = 4;
    while i + 2 < b.len() {
        if b[i - 1] == b' '
            && b[i].is_ascii_digit()
            && b[i + 1].is_ascii_digit()
            && b[i + 2] == b' '
        {
            let nn = &stem[i..i + 2];
            if nn.parse::<u8>().is_ok_and(|n| (1..=15).contains(&n)) {
                let suffix = stem[i + 3..].trim();
                if !suffix.is_empty() {
                    return Some((nn, suffix));
                }
            }
        }
        i += 1;
    }
    None
}
/// 每个角色编号只留一个赢家：首选后缀 > 主题版（非 common）> 名称序；返回 赢家文件名 → 角色。
fn samtoki_winners(stems: impl Iterator<Item = String>) -> BTreeMap<String, &'static str> {
    let table = samtoki_table();
    let mut candidates = BTreeMap::<_, Vec<_>>::new();
    for stem in stems {
        let Some((nn, suffix)) = samtoki_key(&stem) else {
            continue;
        };
        let Some((_, preferred, role)) = table.iter().find(|(n, _, _)| *n == nn) else {
            continue;
        };
        candidates.entry(*role).or_default().push((
            (
                u8::from(suffix != *preferred),
                u8::from(stem.contains(" common ")),
                stem.clone(),
            ),
            *role,
        ));
    }
    let mut winners = BTreeMap::new();
    for (_, mut list) in candidates {
        list.sort();
        let ((_, _, stem), role) = list.into_iter().next().expect("候选非空");
        winners.insert(stem, role);
    }
    winners
}
pub fn extract_roles_for(
    b: &[u8],
    layout: &str,
) -> Result<BTreeMap<String, (String, Vec<u8>)>, String> {
    let all = entries(b)?;
    let samtoki = if layout == "samtoki-btr" {
        samtoki_winners(all.iter().filter_map(|e| {
            let base = e.name.to_lowercase();
            let base = base.rsplit('/').next().unwrap_or("");
            let (stem, ext) = base.rsplit_once('.')?;
            ["cur", "ani"].contains(&ext).then(|| stem.to_owned())
        }))
    } else {
        BTreeMap::new()
    };
    let mut groups: BTreeMap<String, BTreeMap<String, &Entry>> = BTreeMap::new();
    for e in &all {
        let name = e.name.to_lowercase();
        let base = name.rsplit('/').next().unwrap_or("");
        let Some((stem, ext)) = base.rsplit_once('.') else {
            continue;
        };
        if !["cur", "ani"].contains(&ext) {
            continue;
        }
        let direct = if layout == "windows" {
            ROLES
                .iter()
                .find(|(r, _)| r.eq_ignore_ascii_case(stem))
                .map(|(r, _)| *r)
        } else if layout == "samtoki-btr" {
            samtoki.get(stem).copied()
        } else {
            None
        };
        let canonical = match stem {
            "default" => "pointer",
            "ibeam" => "text",
            "unavailiable" => "unavailable",
            "vertical" => "vert",
            "horizontal" => "horz",
            "diagonal_1" => "dgn1",
            "diagonal_2" => "dgn2",
            other => other,
        };
        let Some(role) = direct.or_else(|| {
            if layout == "windows" {
                return None;
            }
            ROLES
                .iter()
                .find(|(_, file)| *file == canonical)
                .map(|(r, _)| *r)
        }) else {
            continue;
        };
        let parent = name.rsplit_once('/').map_or("", |(p, _)| p);
        let group = groups.entry(parent.into()).or_default();
        if group.insert(role.into(), e).is_some() {
            return Err("同目录包含重复指针角色".into());
        }
    }
    let score = |p: &str| {
        let parts: Vec<_> = p.split('/').collect();
        (
            parts
                .iter()
                .any(|s| ["normal", "regular", "32", "32x32"].contains(s)) as u8,
            !p.contains("shadow") && !p.contains("straight_hand"),
            std::cmp::Reverse(p.len()),
        )
    };
    let group = groups
        .iter()
        .filter(|(_, g)| {
            g.contains_key("Arrow")
                && g.contains_key("Hand")
                && g.contains_key("IBeam")
                && g.len() >= 15
        })
        .max_by_key(|(path, _)| score(path))
        .map(|(_, g)| g)
        .ok_or("压缩包没有完整的Windows指针角色文件")?;
    let mut result = BTreeMap::new();
    for (role, e) in group {
        let ext = e.name.rsplit('.').next().unwrap().to_lowercase();
        let data = unpack(b, e)?;
        if !cursor_signature(&data, &ext) {
            return Err(format!("{role} 不是有效指针文件"));
        }
        result.insert(role.clone(), (format!("{role}.{ext}"), data));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let offset = out.len() as u32;
            let crc = crc32fast::hash(data);
            out.extend(0x04034b50u32.to_le_bytes());
            out.extend(20u16.to_le_bytes());
            out.extend([0u8; 8]);
            out.extend(crc.to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(data);
            central.extend(0x02014b50u32.to_le_bytes());
            central.extend(20u16.to_le_bytes());
            central.extend(20u16.to_le_bytes());
            central.extend([0u8; 8]);
            central.extend(crc.to_le_bytes());
            central.extend((data.len() as u32).to_le_bytes());
            central.extend((data.len() as u32).to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            central.extend([0u8; 12]);
            central.extend(offset.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let offset = out.len() as u32;
        let len = central.len() as u32;
        out.extend(central);
        out.extend(0x06054b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend(len.to_le_bytes());
        out.extend(offset.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }
    fn roles() -> Vec<(String, Vec<u8>)> {
        ROLES
            .iter()
            .map(|(_, file)| (format!("Theme/normal/{file}.cur"), vec![0, 0, 2, 0, 1, 0]))
            .collect()
    }
    #[test]
    fn extracts_only_role_files_never_installer_and_checks_crc() {
        let mut files = roles();
        files.push(("Theme/normal/install.inf".into(), b"never run".to_vec()));
        let mut package = zip(&files);
        let roles = extract_roles(&package).unwrap();
        assert_eq!(roles.len(), 17);
        assert!(roles.contains_key("Arrow"));
        package[30 + files[0].0.len() + 5] ^= 1;
        assert!(extract_roles(&package).unwrap_err().contains("校验"));
    }
    #[test]
    fn windows_layout_uses_arrow_not_pointer_for_normal_select() {
        let mut files: Vec<_> = ROLES
            .iter()
            .map(|(role, _)| (format!("Theme/{role}.cur"), vec![0, 0, 2, 0, 1, 0]))
            .collect();
        files.push(("Theme/pointer.cur".into(), vec![0, 0, 2, 0, 2, 0]));
        let roles = extract_roles_for(&zip(&files), "windows").unwrap();
        assert_eq!(roles.len(), 17);
        assert_eq!(roles["Arrow"].1, vec![0, 0, 2, 0, 1, 0]);
    }
    #[test]
    fn samtoki_numbered_layout_picks_preferred_and_theme_variants() {
        let cur = vec![0, 0, 2, 0, 1, 0];
        let loser = vec![0, 0, 2, 0, 8, 0];
        let ani = b"RIFF0000ACON".to_vec();
        let files = vec![
            ("STMC Standard 01 Pointer.cur".into(), cur.clone()),
            ("STMC Standard 01 Pointer (Red).cur".into(), loser.clone()),
            ("STMC Common 01 Pointer.cur".into(), loser.clone()),
            ("STMC Standard 02 Help.cur".into(), cur.clone()),
            (
                "STMC Standard 03 Pointer with Spinner.ani".into(),
                ani.clone(),
            ),
            (
                "STMC Standard 03 Pointer with Hourglass.ani".into(),
                ani.clone(),
            ),
            ("STMC Common 04 Spinner.ani".into(), ani.clone()),
            ("STMC Common 04 Hourglass.ani".into(), ani.clone()),
            ("STMC Common 05 Cross.cur".into(), cur.clone()),
            ("STMC Common 06 Beam.cur".into(), cur.clone()),
            ("STMC Common 07 Pen.cur".into(), cur.clone()),
            ("STMC Common 08 Not Allowed.cur".into(), cur.clone()),
            ("STMC Common 09 NS.cur".into(), cur.clone()),
            ("STMC Common 10 EW.cur".into(), cur.clone()),
            ("STMC Common 11 NWSE.cur".into(), cur.clone()),
            ("STMC Common 12 NESW.cur".into(), cur.clone()),
            ("STMC Common 13 Hand.cur".into(), cur.clone()),
            ("STMC Common 13 Move.cur".into(), loser.clone()),
            ("STMC Standard 14 Mirrored Pointer.cur".into(), cur.clone()),
            ("STMC Common 15 Finger.cur".into(), cur.clone()),
        ];
        let roles = extract_roles_for(&zip(&files), "samtoki-btr").unwrap();
        assert_eq!(roles.len(), 15);
        // 主题版优先于 common 版，括号变体被排除
        assert_eq!(roles["Arrow"].1, cur);
        // 首选后缀优先：spinner 胜过 hourglass，hand 胜过 move
        assert_eq!(roles["AppStarting"].0, "AppStarting.ani");
        assert_eq!(roles["Wait"].0, "Wait.ani");
        assert_eq!(roles["SizeAll"].0, "SizeAll.cur");
    }
    #[test]
    fn samtoki_theme_names_with_digits_still_map_roles() {
        let cur = vec![0, 0, 2, 0, 1, 0];
        let files = vec![
            ("STMC 45-Degree 01 Pointer.cur".into(), cur.clone()),
            ("STMC 45-Degree 02 Help.cur".into(), cur.clone()),
            (
                "STMC 45-Degree 03 Pointer with Spinner.cur".into(),
                cur.clone(),
            ),
            ("STMC 45-Degree 14 Mirrored Pointer.cur".into(), cur.clone()),
            ("STMC Common 04 Spinner.cur".into(), cur.clone()),
            ("STMC Common 05 Cross.cur".into(), cur.clone()),
            ("STMC Common 06 Beam.cur".into(), cur.clone()),
            ("STMC Common 07 Pen.cur".into(), cur.clone()),
            ("STMC Common 08 Not Allowed.cur".into(), cur.clone()),
            ("STMC Common 09 NS.cur".into(), cur.clone()),
            ("STMC Common 10 EW.cur".into(), cur.clone()),
            ("STMC Common 11 NWSE.cur".into(), cur.clone()),
            ("STMC Common 12 NESW.cur".into(), cur.clone()),
            ("STMC Common 13 Hand.cur".into(), cur.clone()),
            ("STMC Common 15 Finger.cur".into(), cur.clone()),
        ];
        let roles = extract_roles_for(&zip(&files), "samtoki-btr").unwrap();
        assert_eq!(roles.len(), 15);
        assert!(roles.contains_key("Arrow"));
    }
    #[test]
    fn samtoki_anime_layout_maps_named_roles_and_ignores_other_variants() {
        let mut files = vec![
            (
                "STMC BTR Ahoge 01 Pointer.cur".into(),
                vec![0, 0, 2, 0, 1, 0],
            ),
            ("STMC BTR Ahoge 02 Help.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            (
                "STMC BTR Ahoge 03 Pointer with Spinner.ani".into(),
                b"RIFF0000ACON".to_vec(),
            ),
            (
                "STMC BTR Ahoge 04 Spinner.ani".into(),
                b"RIFF0000ACON".to_vec(),
            ),
            ("STMC Common 05 Cross.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC Common 06 Beam.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC BTR Ahoge 07 Pen.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            (
                "STMC BTR Ahoge 08 Not Allowed.cur".into(),
                vec![0, 0, 2, 0, 1, 0],
            ),
            ("STMC BTR Ahoge 09 NS.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC BTR Ahoge 10 EW.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC BTR Ahoge 11 NWSE.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC BTR Ahoge 12 NESW.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            ("STMC Common 13 Hand.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            (
                "STMC BTR Ahoge 14 Mirrored Pointer.cur".into(),
                vec![0, 0, 2, 0, 1, 0],
            ),
            ("STMC Common 15 Finger.cur".into(), vec![0, 0, 2, 0, 1, 0]),
            (
                "STMC BTR Ahoge 01 Pointer (Nijika).cur".into(),
                vec![0, 0, 2, 0, 2, 0],
            ),
        ];
        let roles = extract_roles_for(&zip(&files), "samtoki-btr").unwrap();
        assert_eq!(roles.len(), 15);
        assert!(
            roles.contains_key("Arrow")
                && roles.contains_key("Hand")
                && roles.contains_key("IBeam")
        );
        files.pop();
        assert_eq!(
            extract_roles_for(&zip(&files), "samtoki-btr")
                .unwrap()
                .len(),
            15
        );
    }
    #[test]
    fn rejects_traversal_duplicate_names_and_missing_roles() {
        assert!(extract_roles(&zip(&[("../escape.cur".into(), vec![])])).is_err());
        let mut files = roles();
        files.push(files[0].clone());
        assert!(extract_roles(&zip(&files)).is_err());
        assert!(extract_roles(&zip(&[("pointer.cur".into(), vec![0, 0, 2, 0, 1, 0])])).is_err());
    }
    #[test]
    #[ignore = "Read-only upstream package compatibility test; set RAPOO_CURSOR_TEST_ZIP"]
    fn upstream_package_roles_are_loadable_by_windows_without_applying() {
        let path = std::env::var_os("RAPOO_CURSOR_TEST_ZIP").expect("ZIP fixture path required");
        let layout =
            std::env::var("RAPOO_CURSOR_TEST_LAYOUT").unwrap_or_else(|_| "clickgen".into());
        let roles = extract_roles_for(&std::fs::read(path).unwrap(), &layout).unwrap();
        assert!(roles.len() >= 15);
        let folder =
            std::env::temp_dir().join(format!("rapoo-cursor-roles-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        for (_, (name, data)) in roles {
            let path = folder.join(name);
            std::fs::write(&path, data).unwrap();
            let wide: Vec<_> = path
                .to_string_lossy()
                .encode_utf16()
                .chain(Some(0))
                .collect();
            unsafe {
                let cursor = windows::Win32::UI::WindowsAndMessaging::LoadCursorFromFileW(
                    windows::core::PCWSTR(wide.as_ptr()),
                )
                .unwrap();
                windows::Win32::UI::WindowsAndMessaging::DestroyCursor(cursor).unwrap();
            }
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(folder).unwrap();
    }
}
