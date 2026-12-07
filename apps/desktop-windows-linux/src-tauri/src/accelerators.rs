#![allow(unsafe_code)]

use tauri::{Webview, Window};
use webview2_com::AcceleratorKeyPressedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP,
    ICoreWebView2AcceleratorKeyPressedEventArgs,
};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_RMENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_KEYMENU, WM_SYSCOMMAND};

use crate::menu::{self, Keys, Pressed};
use crate::shell::Platform;
use crate::text::Locale;

const REPEATED: i32 = 1 << 30;

// WebView2 keeps the keys pressed in a web view for itself, so neither the menu bar's shortcuts nor Alt and F10
// reach the window that has the menu. It asks the app about each such key first; the app takes the ones that are
// the menu's.
pub fn listen(webview: &Webview, locale: Locale, act: impl Fn(Pressed) + Send + 'static) {
    let _ = webview.with_webview(move |platform| {
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(pressed) = args.as_ref().and_then(|args| read(args, locale)) {
                act(pressed);
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: the controller is alive for this call, on the thread that owns it, and keeps the handler.
        let _ = unsafe {
            platform
                .controller()
                .add_AcceleratorKeyPressed(&handler, &raw mut token)
        };
    });
}

fn read(args: &ICoreWebView2AcceleratorKeyPressedEventArgs, locale: Locale) -> Option<Pressed> {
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
    if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP {
        return (key == u32::from(VK_MENU.0)).then_some(Pressed::MenuBar);
    }
    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
    {
        return None;
    }
    // The keys go to the web view's process and never through this thread's messages, which is all GetKeyState knows.
    // SAFETY: reads the keyboard's state and touches no memory.
    let down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
    // Windows reports AltGr as Ctrl with the right Alt, and many layouts type letters with it: AltGr+O is ó in Polish.
    if down(VK_CONTROL.0) && down(VK_RMENU.0) {
        return None;
    }
    let pressed = menu::pressed(
        Keys {
            ctrl: down(VK_CONTROL.0),
            shift: down(VK_SHIFT.0),
            alt: down(VK_MENU.0),
            key,
        },
        Platform::Windows,
        locale,
    )?;
    // SAFETY: as above.
    let _ = unsafe { args.SetHandled(true) };
    (flags & REPEATED == 0).then_some(pressed)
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
