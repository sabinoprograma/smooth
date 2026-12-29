//! Windows 10/11 virtual desktops: read state from the registry and switch via native shortcuts.
use crate::util::{reg_bytes, reg_text};
use std::mem::size_of;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D, VK_F4, VK_LCONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_TAB};

const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desktops {
    pub count: usize,
    pub current: usize,
    pub names: Vec<String>,
}

impl Default for Desktops {
    fn default() -> Self {
        Self { count: 1, current: 0, names: vec!["1".into()] }
    }
}

fn guid_string(b: &[u8]) -> Option<String> {
    if b.len() < 16 {
        return None;
    }
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    Some(format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        d1, d2, d3, b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    ))
}

/// Read the ordered list of virtual desktops and which one is active.
pub fn read() -> Desktops {
    let ids = reg_bytes(HKEY_CURRENT_USER, ROOT, "VirtualDesktopIDs").unwrap_or_default();
    let cur = reg_bytes(HKEY_CURRENT_USER, ROOT, "CurrentVirtualDesktop").unwrap_or_default();
    let guids: Vec<&[u8]> = ids.chunks_exact(16).collect();
    if guids.is_empty() {
        return Desktops::default();
    }
    let current = if cur.len() == 16 {
        guids.iter().position(|g| *g == cur.as_slice()).unwrap_or(0)
    } else {
        0
    };
    let names = guids
        .iter()
        .enumerate()
        .map(|(i, g)| {
            guid_string(g)
                .and_then(|s| reg_text(HKEY_CURRENT_USER, &format!(r"{ROOT}\Desktops\{s}"), "Name"))
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| format!("{}", i + 1))
        })
        .collect();
    Desktops { count: guids.len(), current, names }
}

fn key_input(vk: VIRTUAL_KEY, up: bool, ext: bool) -> INPUT {
    let mut flags = Default::default();
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if ext {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() },
        },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}

/// Switch from desktop `from` to desktop `to` using native Win+Ctrl+Left/Right.
pub fn switch(from: usize, to: usize) {
    if from == to {
        return;
    }
    let (vk, steps) = if to > from { (VK_RIGHT, to - from) } else { (VK_LEFT, from - to) };
    send(&[key_input(VK_LCONTROL, false, false), key_input(VK_LWIN, false, true)]);
    for step in 0..steps {
        send(&[key_input(vk, false, true), key_input(vk, true, true)]);
        if step + 1 < steps {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    send(&[key_input(VK_LWIN, true, true), key_input(VK_LCONTROL, true, false)]);
}

/// Create a new virtual desktop (Win+Ctrl+D).
pub fn create() {
    send(&[
        key_input(VK_LCONTROL, false, false),
        key_input(VK_LWIN, false, true),
        key_input(VK_D, false, false),
        key_input(VK_D, true, false),
        key_input(VK_LWIN, true, true),
        key_input(VK_LCONTROL, true, false),
    ]);
}

/// Close the current virtual desktop (Win+Ctrl+F4).
pub fn close_current() {
    send(&[
        key_input(VK_LCONTROL, false, false),
        key_input(VK_LWIN, false, true),
        key_input(VK_F4, false, false),
        key_input(VK_F4, true, false),
        key_input(VK_LWIN, true, true),
        key_input(VK_LCONTROL, true, false),
    ]);
}

/// Open Windows Task View (Win+Tab).
pub fn task_view() {
    send(&[
        key_input(VK_LWIN, false, true),
        key_input(VK_TAB, false, false),
        key_input(VK_TAB, true, false),
        key_input(VK_LWIN, true, true),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_guid_bytes_in_windows_order() {
        let bytes = [0xA8, 0x42, 0x63, 0xC3, 0xB7, 0xB3, 0xDA, 0x4F, 0x9C, 0x17, 0x77, 0x06, 0xEF, 0x56, 0x76, 0x95];
        assert_eq!(guid_string(&bytes).as_deref(), Some("{C36342A8-B3B7-4FDA-9C17-7706EF567695}"));
    }
}
