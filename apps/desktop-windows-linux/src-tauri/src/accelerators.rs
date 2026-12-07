#![allow(unsafe_code)]

use std::sync::{Arc, Mutex, PoisonError};

use tauri::{Webview, Window};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP,
    ICoreWebView2AcceleratorKeyPressedEventArgs,
};
use webview2_com::{AcceleratorKeyPressedEventHandler, FocusChangedEventHandler};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx, VIRTUAL_KEY, VK_CAPITAL,
    VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, SC_KEYMENU,
    WM_SYSCOMMAND,
};

use crate::menu::{self, Keys, Pressed, Typed};
use crate::shell::Platform;
use crate::text::Locale;

const REPEATED: i32 = 1 << 30;
const HELD: u8 = 0x80;
// Leaves the layout's pending dead key as it is, so asking what a key types doesn't change what the person types.
const KEEP_KEYBOARD_STATE: u32 = 1 << 2;

// WebView2 keeps the keys pressed in a web view for itself, so neither the menu bar's shortcuts nor Alt and F10
// reach the window that has the menu. It asks the app about each such key first; the app takes the ones that are
// the menu's.
pub fn listen(webview: &Webview, locale: Locale, act: impl Fn(Pressed) + Send + 'static) {
    let _ = webview.with_webview(move |platform| {
        let held = Arc::new(Mutex::new(Held::default()));
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new({
            let held = Arc::clone(&held);
            move |_, args| {
                let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
                let pressed = args.as_ref().and_then(|args| read(args, &mut held, locale));
                drop(held);
                if let Some(pressed) = pressed {
                    act(pressed);
                }
                Ok(())
            }
        }));
        let left = FocusChangedEventHandler::create(Box::new(move |_, _| {
            *held.lock().unwrap_or_else(PoisonError::into_inner) = Held::default();
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the controller is alive for these calls, on the thread that owns it, and keeps the handlers.
        unsafe {
            let controller = platform.controller();
            let _ = controller.add_AcceleratorKeyPressed(&handler, &raw mut token);
            let _ = controller.add_LostFocus(&left, &raw mut token);
        }
    });
}

fn read(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    held: &mut Held,
    locale: Locale,
) -> Option<Pressed> {
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let (mut key, mut flags) = (0, 0);
    // SAFETY: WebView2 passes live arguments for the length of the call, and each pointer is to a local of the type
    // the method writes.
    unsafe {
        args.KeyEventKind(&raw mut kind).ok()?;
        args.VirtualKey(&raw mut key).ok()?;
        args.KeyEventLParam(&raw mut flags).ok()?;
    }
    // Windows reports Alt's release as a system key only when no other key was pressed with it, which is the press
    // that moves to the menu bar.
    let is_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
    held.note(key, is_down);
    if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP {
        return (key == u32::from(VK_MENU.0)).then_some(Pressed::MenuBar);
    }
    if !is_down {
        return None;
    }
    // The keys go to the web view's process and never through this thread's messages, which is all GetKeyState knows.
    // WebView2 asks a moment after the press, when a press that a program sent is already over, so the Ctrl and Alt
    // it told of count as well. It tells nothing of Shift.
    // SAFETY: reads the keyboard's state and touches no memory.
    let down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    let (ctrl, shift, alt) = (
        held.ctrl || down(VK_CONTROL.0),
        down(VK_SHIFT.0),
        held.alt || down(VK_MENU.0),
    );
    let pressed = menu::pressed(
        Keys {
            ctrl,
            shift,
            alt,
            key,
            typed: typed(key, flags, shift),
        },
        Platform::Windows,
        locale,
    )?;
    // SAFETY: as above.
    let _ = unsafe { args.SetHandled(true) };
    (flags & REPEATED == 0).then_some(pressed)
}

// The layout is the one of the thread that has the keyboard, which is the web view's and not the app's own.
fn typed(key: u32, flags: i32, shift: bool) -> Typed {
    let mut focus = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..GUITHREADINFO::default()
    };
    // SAFETY: the structure is a local with its size set, and a window that is gone gives thread 0, this one.
    let layout = unsafe {
        let _ = GetGUIThreadInfo(0, &raw mut focus);
        GetKeyboardLayout(GetWindowThreadProcessId(focus.hwndFocus, None))
    };
    let scan = (flags >> 16) as u32 & 0xff;
    // Caps Lock changes what some layouts type: on the older French one it swaps the digits with the signs.
    // SAFETY: reads the keyboard's state and touches no memory.
    let caps_lock = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0;
    let types = |held: &[VIRTUAL_KEY]| {
        let mut keyboard = [0_u8; 256];
        if let Some(key) = keyboard.get_mut(usize::from(VK_CAPITAL.0)) {
            *key = u8::from(caps_lock);
        }
        for key in held {
            if let Some(key) = keyboard.get_mut(usize::from(key.0)) {
                *key = HELD;
            }
        }
        let mut text = [0_u16; 8];
        // SAFETY: both buffers are locals of the lengths the call is told, and the flag keeps it from changing
        // the keyboard's state.
        let length = unsafe {
            ToUnicodeEx(
                key,
                scan,
                &keyboard,
                &mut text,
                KEEP_KEYBOARD_STATE,
                Some(layout),
            )
        };
        character(length, text[0])
    };
    let with_ctrl_and_alt = if shift {
        types(&[VK_CONTROL, VK_MENU, VK_SHIFT])
    } else {
        types(&[VK_CONTROL, VK_MENU])
    };
    Typed {
        plain: types(&[]),
        shifted: types(&[VK_SHIFT]),
        with_ctrl_and_alt: with_ctrl_and_alt.is_some(),
    }
}

// Ctrl and Alt as WebView2 has told of them: it asks about each press and each release of the two, and a web view
// that loses the keyboard hears of no release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    ctrl: bool,
    alt: bool,
}

impl Held {
    fn note(&mut self, key: u32, down: bool) {
        if key == u32::from(VK_CONTROL.0) {
            self.ctrl = down;
        } else if key == u32::from(VK_MENU.0) {
            self.alt = down;
        }
    }
}

// What ToUnicodeEx says a key types: the count of UTF-16 units it wrote, negative for a dead key.
fn character(length: i32, first: u16) -> Option<char> {
    match length {
        0 => None,
        1 => char::from_u32(u32::from(first)).filter(|typed| !typed.is_control()),
        // A dead key types its accent with the next key, and some keys type several characters at once.
        _ => Some(' '),
    }
}

// What Windows itself sends a window for Alt with a letter, or for Alt alone.
pub fn open_menu(window: &Window, key: Option<char>) {
    let Ok(window) = window.hwnd() else {
        return;
    };
    let key = key.map_or(0, |key| key.to_ascii_lowercase() as isize);
    // SAFETY: posts a message to the app's own live window.
    let _ = unsafe {
        PostMessageW(
            Some(window),
            WM_SYSCOMMAND,
            WPARAM(SC_KEYMENU as usize),
            LPARAM(key),
        )
    };
}

#[cfg(test)]
mod tests {
    use super::{Held, VK_CONTROL, VK_MENU, VK_SHIFT, character};

    #[test]
    fn ctrl_and_alt_count_as_held_from_their_press_to_their_release() {
        let mut held = Held::default();
        held.note(u32::from(VK_CONTROL.0), true);
        held.note(u32::from(VK_SHIFT.0), true);
        held.note(0x31, true);
        held.note(0x31, false);
        assert_eq!(
            held,
            Held {
                ctrl: true,
                alt: false
            }
        );
        held.note(u32::from(VK_MENU.0), true);
        held.note(u32::from(VK_CONTROL.0), false);
        assert_eq!(
            held,
            Held {
                ctrl: false,
                alt: true
            }
        );
        held.note(u32::from(VK_MENU.0), false);
        assert_eq!(held, Held::default());
    }

    #[test]
    fn a_key_types_its_character() {
        assert_eq!(character(1, u16::from(b'-')), Some('-'));
        assert_eq!(character(1, 0xf3), Some('ó'));
    }

    #[test]
    fn a_key_with_no_character_or_a_control_character_types_nothing() {
        assert_eq!(character(0, 0), None);
        assert_eq!(character(1, 0x0f), None);
    }

    #[test]
    fn a_dead_key_and_a_key_with_several_characters_type_something() {
        assert_eq!(character(-1, 0xb4), Some(' '));
        assert_eq!(character(2, 0x1ecd), Some(' '));
    }
}
