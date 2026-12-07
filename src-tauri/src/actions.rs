use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyState {
    pub func: u16,
    pub value: u16,
}

const MODIFIERS: [(&str, u16); 4] = [("Ctrl", 1), ("Shift", 2), ("Alt", 4), ("Win", 8)];

// Known device actions; unknown values are preserved by the raw codec.
const BASIC_ACTIONS: [(&str, u16, u16); 19] = [
    ("disabled", 7, 0),
    ("left", 3, 1),
    ("middle", 3, 4),
    ("right", 3, 2),
    ("back", 3, 8),
    ("forward", 3, 16),
    ("scrollUp", 11, 1),
    ("scrollDown", 11, 2),
    ("scrollLeft", 12, 1),
    ("scrollRight", 12, 2),
    ("win", 2, 8),
    ("computer", 4, 0x9401),
    ("dpiCycle", 8, 3),
    ("closeWindow", 2, 0x3d04),
    ("lockPC", 2, 0x0f08),
    ("run", 2, 0x1508),
    ("showDesktop", 2, 0x0708),
    ("zoomIn", 2, 0x5708),
    ("zoomOut", 2, 0x5608),
];

pub fn hid_code(key: &str) -> Option<u16> {
    if key.len() == 1 {
        let byte = key.as_bytes()[0];
        if byte.is_ascii_uppercase() {
            return Some(u16::from(byte - b'A') + 4);
        }
        if (b'1'..=b'9').contains(&byte) {
            return Some(u16::from(byte - b'1') + 30);
        }
        if byte == b'0' {
            return Some(39);
        }
    }
    if let Some(number) = key.strip_prefix('F').and_then(|s| s.parse::<u16>().ok()) {
        if (1..=12).contains(&number) {
            return Some(57 + number);
        }
    }
    match key {
        "Enter" => Some(40),
        "Escape" => Some(41),
        "Backspace" => Some(42),
        "Tab" => Some(43),
        "Space" => Some(44),
        "Home" => Some(74),
        "PageUp" => Some(75),
        "Delete" => Some(76),
        "End" => Some(77),
        "PageDown" => Some(78),
        "ArrowRight" => Some(79),
        "ArrowLeft" => Some(80),
        "ArrowDown" => Some(81),
        "ArrowUp" => Some(82),
        _ => None,
    }
}

pub fn encode(action: &str) -> Result<KeyState, String> {
    if let Some((_, mask)) = MODIFIERS.iter().find(|(name, _)| *name == action) {
        return Ok(KeyState {
            func: 2,
            value: *mask,
        });
    }
    if let Some(raw) = action.strip_prefix("raw:") {
        let (func, value) = raw.split_once(':').ok_or("原有按键格式无效")?;
        return Ok(KeyState {
            func: func.parse().map_err(|_| "功能码无效")?,
            value: value.parse().map_err(|_| "按键值无效")?,
        });
    }
    if let Some((_, func, value)) = BASIC_ACTIONS.iter().find(|(name, _, _)| *name == action) {
        return Ok(KeyState {
            func: *func,
            value: *value,
        });
    }
    if let Some(combo) = action.strip_prefix("combo:") {
        let mut parts: Vec<_> = combo.split('+').collect();
        let usage = parts.pop().and_then(hid_code).ok_or("组合键主键无效")?;
        if parts.is_empty() || parts.len() > MODIFIERS.len() {
            return Err("请选择 1–4 个修饰键".into());
        }
        let mut mask = 0;
        for name in parts {
            let bit = MODIFIERS
                .iter()
                .find(|(modifier, _)| *modifier == name)
                .map(|(_, bit)| *bit)
                .ok_or("组合键修饰键无效")?;
            if mask & bit != 0 {
                return Err("组合键修饰键重复".into());
            }
            mask |= bit;
        }
        // Modifier combinations store the mask before the HID usage.
        return Ok(KeyState {
            func: 2,
            value: mask | (usage << 8),
        });
    }
    if let Some(value) = hid_code(action) {
        return Ok(KeyState { func: 1, value });
    }
    Err("这个动作的设备编码尚未核验，未写入鼠标。".into())
}

pub fn decode_for_profile(key: KeyState, requested: &str) -> String {
    // Some shortcuts share a wire value with named built-in actions. Keep an
    // explicitly recorded combination only when it encodes to this exact key.
    if requested.starts_with("combo:") && encode(requested).ok() == Some(key) {
        return requested.to_owned();
    }
    decode(key)
}

pub fn decode(key: KeyState) -> String {
    if let Some((name, _, _)) = BASIC_ACTIONS
        .iter()
        .find(|(_, func, value)| *func == key.func && *value == key.value)
    {
        return (*name).into();
    }
    if key.func == 2 && (1..=15).contains(&(key.value & 0xff)) {
        if let Some((name, _)) = MODIFIERS.iter().find(|(_, mask)| *mask == key.value) {
            return (*name).into();
        }
        if let Some(name) = single_key_name(key.value >> 8) {
            let mut parts: Vec<_> = MODIFIERS
                .iter()
                .filter(|(_, bit)| key.value & bit != 0)
                .map(|(name, _)| (*name).to_owned())
                .collect();
            parts.push(name);
            return format!("combo:{}", parts.join("+"));
        }
    }
    if key.func == 1 {
        if let Some(name) = single_key_name(key.value) {
            return name;
        }
    }
    format!("raw:{}:{}", key.func, key.value)
}

fn single_key_name(usage: u16) -> Option<String> {
    (b'A'..=b'Z')
        .map(|c| (c as char).to_string())
        .chain((0..=9).map(|i| i.to_string()))
        .chain((1..=12).map(|i| format!("F{i}")))
        .chain(
            [
                "Enter",
                "Escape",
                "Backspace",
                "Tab",
                "Space",
                "Home",
                "End",
                "PageUp",
                "PageDown",
                "Delete",
                "ArrowUp",
                "ArrowDown",
                "ArrowLeft",
                "ArrowRight",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .find(|name| hid_code(name) == Some(usage))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_single_keys_match_capture() {
        assert_eq!(encode("Z").unwrap(), KeyState { func: 1, value: 29 });
        assert_eq!(encode("Q").unwrap().value, 20);
        assert_eq!(encode("F8").unwrap().value, 65);
    }
    #[test]
    fn raw_values_roundtrip_without_assuming_semantics() {
        let key = KeyState { func: 12, value: 2 };
        assert_eq!(encode(&decode(key)).unwrap(), key);
        assert!(encode("raw:65536:0").is_err());
        for key in [
            KeyState {
                func: 2,
                value: 0x1450,
            },
            KeyState { func: 0, value: 0 },
            KeyState { func: 7, value: 1 },
        ] {
            assert!(decode(key).starts_with("raw:"));
            assert_eq!(encode(&decode(key)).unwrap(), key);
        }
    }
    #[test]
    fn recorded_combinations_keep_their_spelling_when_a_builtin_has_the_same_wire_value() {
        for (shortcut, builtin) in [
            ("combo:Win+R", "run"),
            ("combo:Alt+F4", "closeWindow"),
            ("combo:Win+L", "lockPC"),
        ] {
            let key = encode(shortcut).unwrap();
            assert_eq!(decode(key), builtin);
            assert_eq!(decode_for_profile(key, shortcut), shortcut);
            assert_eq!(decode_for_profile(key, builtin), builtin);
            assert_eq!(decode_for_profile(key, "combo:Ctrl+C"), builtin);
        }
    }
    #[test]
    fn combinations_follow_vendor_modifier_then_usage_byte_order() {
        for (action, value) in [
            ("combo:Ctrl+Q", 0x1401),
            ("combo:Ctrl+C", 0x0601),
            ("combo:Alt+A", 0x0404),
            ("combo:Ctrl+Shift+S", 0x1603),
            ("combo:Ctrl+Alt+F8", 0x4105),
            ("combo:Shift+F8", 0x4102),
            ("combo:Alt+Tab", 0x2b04),
            ("combo:Win+R", 0x1508),
            ("combo:Ctrl+Shift+Alt+Win+Delete", 0x4c0f),
        ] {
            let key = KeyState { func: 2, value };
            assert_eq!(encode(action).unwrap(), key);
            assert_eq!(encode(&decode(key)).unwrap(), key);
        }
        assert_eq!(
            encode("combo:Win+Ctrl+Q").unwrap(),
            encode("combo:Ctrl+Win+Q").unwrap()
        );
        for action in [
            "combo:Q",
            "combo:Ctrl+Ctrl+Q",
            "combo:Meta+Q",
            "combo:Ctrl+Unknown",
            "combo:Ctrl+",
            "combo:+Q",
        ] {
            assert!(encode(action).is_err(), "{action}");
        }
    }
    #[test]
    fn disable_and_known_basic_actions_roundtrip() {
        assert_eq!(encode("disabled").unwrap(), KeyState { func: 7, value: 0 });
        for action in [
            "disabled",
            "left",
            "middle",
            "right",
            "win",
            "back",
            "forward",
            "scrollLeft",
            "scrollRight",
        ] {
            assert_eq!(decode(encode(action).unwrap()), action);
        }
    }
    #[test]
    fn navigation_and_wheel_codes_have_distinct_vendor_meanings() {
        for (action, func, value) in [
            ("back", 3, 8),
            ("forward", 3, 16),
            ("scrollUp", 11, 1),
            ("scrollDown", 11, 2),
            ("scrollLeft", 12, 1),
            ("scrollRight", 12, 2),
            ("computer", 4, 0x9401),
            ("dpiCycle", 8, 3),
            ("closeWindow", 2, 0x3d04),
            ("lockPC", 2, 0x0f08),
            ("run", 2, 0x1508),
            ("showDesktop", 2, 0x0708),
            ("zoomIn", 2, 0x5708),
            ("zoomOut", 2, 0x5608),
        ] {
            let key = KeyState { func, value };
            assert_eq!(encode(action).unwrap(), key);
            assert_eq!(decode(key), action);
        }
        for key in [
            KeyState {
                func: 0x103,
                value: 8,
            },
            KeyState { func: 8, value: 5 },
            KeyState {
                func: 4,
                value: 0x9402,
            },
        ] {
            assert!(decode(key).starts_with("raw:"));
            assert_eq!(encode(&decode(key)).unwrap(), key);
        }
    }
    #[test]
    fn modifier_selection_does_not_include_a_previous_custom_key() {
        for (name, mask) in MODIFIERS {
            let key = encode(name).unwrap();
            assert_eq!(
                key,
                KeyState {
                    func: 2,
                    value: mask
                }
            );
            assert_eq!(key.value >> 8, 0);
            assert_eq!(encode(&decode(key)).unwrap(), key);
        }
    }
}
