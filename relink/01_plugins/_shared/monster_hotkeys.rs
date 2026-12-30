use alloc::ffi::CString;
use forge::fs::romfs;
use forge::input::{Button, Input};
use forge::log::prelude::*;
use forge::mt::fs::{MtFile, OpenMode};

const BUTTONS: [(&str, Button); 16] = [
    ("A", Button::A),
    ("B", Button::B),
    ("X", Button::X),
    ("Y", Button::Y),
    ("StickL", Button::StickL),
    ("StickR", Button::StickR),
    ("L", Button::L),
    ("R", Button::R),
    ("ZL", Button::ZL),
    ("ZR", Button::ZR),
    ("Plus", Button::Plus),
    ("Minus", Button::Minus),
    ("Left", Button::Left),
    ("Up", Button::Up),
    ("Right", Button::Right),
    ("Down", Button::Down),
];

const BUTTON_MASK: u32 = 0xffff;
const TRIGGER_SHIFT: u32 = 16;

pub const fn bit(button: Button) -> u32 {
    1 << button as u32
}

// Keep the entire binding in one atomic word at the call sites. The lower
// bits are the required buttons and the upper bits identify the last button.
pub const fn binding(trigger: Button, modifiers: u32) -> u32 {
    let trigger = trigger as u32;
    (trigger << TRIGGER_SHIFT) | (1 << trigger) | modifiers
}

fn all_down(mask: u32) -> bool {
    BUTTONS.into_iter().enumerate().all(|(index, (_, button))| {
        mask & (1 << index) == 0 || Input::is_button_down(button)
    })
}

#[allow(dead_code)]
pub fn is_down(binding: u32) -> bool {
    all_down(binding & BUTTON_MASK)
}

#[allow(dead_code)]
pub fn is_pressed(binding: u32) -> bool {
    let trigger = (binding >> TRIGGER_SHIFT) as usize;
    all_down((binding & BUTTON_MASK) & !(1 << trigger))
        && BUTTONS.into_iter().nth(trigger).is_some_and(|(_, button)| Input::is_button_pressed(button))
}

fn parse_binding(value: &str) -> Option<u32> {
    let mut mask = 0;
    let mut trigger = 0;
    for token in value.split('+') {
        trigger = BUTTONS.iter().position(|(name, _)| name.eq_ignore_ascii_case(token.trim()))?;
        let bit = 1 << trigger;
        if mask & bit != 0 {
            return None;
        }
        mask |= bit;
    }
    Some(((trigger as u32) << TRIGGER_SHIFT) | mask)
}

pub fn load<const N: usize>(file_name: &str, keys: [&str; N], defaults: [u32; N]) -> [u32; N] {
    let path = CString::new(alloc::format!(
        "{}:/nativeNX/plugins/{}",
        romfs::mount_point(),
        file_name,
    ))
    .expect("valid ROMFS path");
    let Ok(file) = MtFile::open(&path, OpenMode::Read) else {
        info!("{} unavailable; using default hotkeys", file_name);
        return defaults;
    };

    let mut buffer = [0u8; 4096];
    let size = file.size();
    let text = buffer.get_mut(..size).and_then(|bytes| {
        if file.read(bytes) != size {
            return None;
        }
        core::str::from_utf8(bytes).ok()
    });
    file.close();
    let Some(text) = text else {
        warn!("{} unreadable; using default hotkeys", file_name);
        return defaults;
    };

    let mut result = defaults;
    let mut hotkeys_section = true;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split([';', '#']).next().unwrap_or("").trim();
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            hotkeys_section = section.trim().eq_ignore_ascii_case("Hotkeys");
            continue;
        }
        if !hotkeys_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some(index) = keys.iter().position(|name| name.eq_ignore_ascii_case(key.trim())) else {
            continue;
        };
        result[index] = match parse_binding(value) {
            Some(binding) => {
                info!("{}: {} = {}", file_name, keys[index], value.trim());
                binding
            }
            None => {
                warn!("{}: invalid {}; using its default hotkey", file_name, keys[index]);
                defaults[index]
            }
        };
    }
    result
}
