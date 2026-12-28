use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};
use uuid::Uuid;

use crate::host::InstallState;
use crate::instances::Instance;
use crate::shell::Platform;
use crate::text::Locale;

pub const INSTANCE: &str = "instance:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    AddInstance,
    SwitchInstance,
    Print,
    Settings,
    Quit,
    Back,
    Forward,
    Reload,
    ToggleSidebar,
    ActualSize,
    ZoomIn,
    ZoomOut,
    FullScreen,
    OpenInBrowser,
    CopyAddress,
    NewLocal,
    StartLocal,
    StopLocal,
    RestartLocal,
    LocalLog,
    CopyApiAddress,
    ShowFolder,
    DeleteLocal,
    Help,
    GitHub,
    Updates,
    About,
}

impl Command {
    pub const ALL: [Self; 27] = [
        Self::AddInstance,
        Self::SwitchInstance,
        Self::Print,
        Self::Settings,
        Self::Quit,
        Self::Back,
        Self::Forward,
        Self::Reload,
        Self::ToggleSidebar,
        Self::ActualSize,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::FullScreen,
        Self::OpenInBrowser,
        Self::CopyAddress,
        Self::NewLocal,
        Self::StartLocal,
        Self::StopLocal,
        Self::RestartLocal,
        Self::LocalLog,
        Self::CopyApiAddress,
        Self::ShowFolder,
        Self::DeleteLocal,
        Self::Help,
        Self::GitHub,
        Self::Updates,
        Self::About,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::AddInstance => "add-instance",
            Self::SwitchInstance => "switch-instance",
            Self::Print => "print",
            Self::Settings => "settings",
            Self::Quit => "quit",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Reload => "reload",
            Self::ToggleSidebar => "toggle-sidebar",
            Self::ActualSize => "actual-size",
            Self::ZoomIn => "zoom-in",
            Self::ZoomOut => "zoom-out",
            Self::FullScreen => "full-screen",
            Self::OpenInBrowser => "open-in-browser",
            Self::CopyAddress => "copy-address",
            Self::NewLocal => "new-local",
            Self::StartLocal => "start-local",
            Self::StopLocal => "stop-local",
            Self::RestartLocal => "restart-local",
            Self::LocalLog => "local-log",
            Self::CopyApiAddress => "copy-api-address",
            Self::ShowFolder => "show-folder",
            Self::DeleteLocal => "delete-local",
            Self::Help => "help",
            Self::GitHub => "github",
            Self::Updates => "updates",
            Self::About => "about",
        }
    }

    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }

    const fn text(self, platform: Platform) -> &'static str {
        match self {
            Self::AddInstance => "menu.addInstance",
            Self::SwitchInstance => "menu.switchInstance",
            Self::Print => "menu.print",
            Self::Settings => "menu.settings",
            Self::Quit => match platform {
                Platform::Windows => "menu.exit",
                Platform::Linux => "menu.quit",
            },
            Self::Back => "menu.back",
            Self::Forward => "menu.forward",
            Self::Reload => "menu.reload",
            Self::ToggleSidebar => "menu.toggleSidebar",
            Self::ActualSize => "menu.actualSize",
            Self::ZoomIn => "menu.zoomIn",
            Self::ZoomOut => "menu.zoomOut",
            Self::FullScreen => "menu.fullScreen",
            Self::OpenInBrowser => "menu.openInBrowser",
            Self::CopyAddress => "menu.copyAddress",
            Self::NewLocal => "menu.newLocal",
            Self::StartLocal => "menu.startLocal",
            Self::StopLocal => "menu.stopLocal",
            Self::RestartLocal => "menu.restartLocal",
            Self::LocalLog => "menu.localLog",
            Self::CopyApiAddress => "menu.copyApiAddress",
            Self::ShowFolder => "menu.showFolder",
            Self::DeleteLocal => "menu.deleteLocal",
            Self::Help => "menu.help.docs",
            Self::GitHub => "menu.help.github",
            Self::Updates => "menu.help.updates",
            Self::About => "menu.help.about",
        }
    }

    // Windows closes an app with Alt+F4 and shows no key beside Exit; Linux desktops use Ctrl+Q.
    pub const fn shortcut(self, platform: Platform) -> Option<&'static str> {
        match self {
            Self::AddInstance => Some("Ctrl+Shift+N"),
            Self::SwitchInstance => Some("Ctrl+Shift+O"),
            Self::Print => Some("Ctrl+P"),
            Self::Settings => Some("Ctrl+,"),
            Self::Quit => match platform {
                Platform::Windows => None,
                Platform::Linux => Some("Ctrl+Q"),
            },
            Self::Back => Some("Alt+Left"),
            Self::Forward => Some("Alt+Right"),
            Self::Reload => Some("Ctrl+R"),
            Self::ToggleSidebar => Some("Ctrl+Alt+S"),
            Self::ActualSize => Some("Ctrl+0"),
            Self::ZoomIn => Some("Ctrl+="),
            Self::ZoomOut => Some("Ctrl+-"),
            Self::FullScreen => Some("F11"),
            Self::OpenInBrowser => Some("Ctrl+Alt+O"),
            Self::CopyAddress => Some("Ctrl+Shift+Alt+C"),
            Self::Help => Some("F1"),
            Self::GitHub | Self::Updates | Self::About => None,
            Self::NewLocal
            | Self::StartLocal
            | Self::StopLocal
            | Self::RestartLocal
            | Self::LocalLog
            | Self::CopyApiAddress
            | Self::ShowFolder
            | Self::DeleteLocal => None,
        }
    }

    // A second key for a command, which the menu doesn't show: F5 reloads in every browser on both systems.
    pub const fn also(self) -> Option<&'static str> {
        match self {
            Self::Reload => Some("F5"),
            _ => None,
        }
    }

    // What acts on the page in front has nothing to act on while the selector or a problem is shown.
    pub const fn needs_page(self) -> bool {
        matches!(
            self,
            Self::Print
                | Self::Settings
                | Self::Back
                | Self::Forward
                | Self::ToggleSidebar
                | Self::ActualSize
                | Self::ZoomIn
                | Self::ZoomOut
                | Self::OpenInBrowser
                | Self::CopyAddress
        )
    }

    pub const fn needs_instance(self) -> bool {
        matches!(self, Self::Reload)
    }
}

const F10: u32 = 0x79;

// What a key types on the keyboard layout in use. A layout the app can't read types nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Typed {
    pub plain: Option<char>,
    pub shifted: Option<char>,
    // With Ctrl and Alt, which is what Windows reports for AltGr: ó on the O of a Polish keyboard.
    pub with_ctrl_and_alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: u32,
    pub typed: Typed,
}

impl Keys {
    // Plus and minus are where the layout has them, as in Chromium: the 6 of a French keyboard types a minus, and
    // the key beside the German Ü a plus. Shift doesn't count, because some layouts need it for the plus.
    fn sign(self) -> Option<&'static str> {
        let Typed { plain, shifted, .. } = self.typed;
        let now = if self.shift { shifted } else { plain };
        match (now, plain, shifted) {
            (Some('+'), ..) => Some("="),
            (Some('-'), ..) => Some("-"),
            (Some('0'..='9'), ..) => None,
            // A Czech keyboard's equals key has no plus: its Shift types a percent sign.
            (_, Some('+'), _) | (_, Some('='), Some('+')) | (Some('='), Some('='), _) => Some("="),
            (_, Some('-'), _) => Some("-"),
            (_, None, None) => match self.key {
                0xbb => Some("="),
                0xbd => Some("-"),
                _ => None,
            },
            _ => None,
        }
    }

    // A French keyboard types its digits with Shift, and its 6 is a minus without.
    fn shifted_digit(self) -> Option<char> {
        let Typed { plain, shifted, .. } = self.typed;
        let digit = shifted.filter(char::is_ascii_digit)?;
        (self.shift && !plain.is_some_and(|plain| plain.is_ascii_digit())).then_some(digit)
    }

    // The names the shortcuts above are written in, for Windows' virtual-key codes.
    fn shortcut(self) -> Option<String> {
        if self.ctrl && self.alt && self.typed.with_ctrl_and_alt {
            return None;
        }
        let sign = self.sign();
        let digit = self.shifted_digit();
        let key = match self.key {
            // The number pad's digits, plus and minus do what the same keys of the main block do.
            0x6b => "=".to_owned(),
            0x6d => "-".to_owned(),
            0x60..=0x69 => (self.key - 0x60).to_string(),
            _ if sign.is_some() => sign?.to_owned(),
            _ if digit.is_some() => digit?.to_string(),
            0x25 => "Left".to_owned(),
            0x27 => "Right".to_owned(),
            0x30..=0x39 | 0x41..=0x5a => char::from_u32(self.key)?.to_string(),
            0x70..=0x7b => format!("F{}", self.key - 0x6f),
            0xbc => ",".to_owned(),
            _ => return None,
        };
        let held = [
            (self.ctrl, "Ctrl+"),
            (self.shift && sign.is_none() && digit.is_none(), "Shift+"),
            (self.alt, "Alt+"),
        ];
        let held: String = held
            .into_iter()
            .filter_map(|(held, name)| held.then_some(name))
            .collect();
        Some(held + &key)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Command(Command),
    // The place in the Instance menu, from 0.
    Instance(usize),
    // A menu of the menu bar, by the letter underlined in its title.
    Menu(char),
    MenuBar,
}

const TITLES: [&str; 5] = [
    "menu.file",
    "menu.edit",
    "menu.view",
    "menu.instance",
    "menu.help",
];

fn access_keys(locale: Locale) -> impl Iterator<Item = char> {
    TITLES.into_iter().filter_map(move |title| {
        let title = locale.text(title);
        let (_, marked) = title.split_once('&')?;
        marked.chars().next().map(|key| key.to_ascii_uppercase())
    })
}

pub fn pressed(keys: Keys, platform: Platform, locale: Locale) -> Option<Pressed> {
    if keys.key == F10 && !keys.ctrl && !keys.shift && !keys.alt {
        return Some(Pressed::MenuBar);
    }
    if keys.alt && !keys.ctrl && !keys.shift {
        let letter = char::from_u32(keys.key).filter(char::is_ascii_uppercase);
        if let Some(key) = letter.filter(|key| access_keys(locale).any(|known| known == *key)) {
            return Some(Pressed::Menu(key));
        }
    }
    let shortcut = keys.shortcut()?;
    if let Some(command) = Command::ALL.into_iter().find(|command| {
        let known = Some(shortcut.as_str());
        command.shortcut(platform) == known || command.also() == known
    }) {
        return Some(Pressed::Command(command));
    }
    (0..9)
        .find(|index| shortcut == instance_shortcut(*index))
        .map(Pressed::Instance)
}

// GTK gives a menu item one accelerator and matches it to the key exactly, so Ctrl+= is not the plus a German
// keyboard has on a key of its own, nor the number pad's. These are the other keys for the menu's commands, by
// the names GDK gives them; Shift doesn't count for the plus, because an American keyboard needs it.
#[cfg(any(target_os = "linux", test))]
pub fn unlisted(ctrl: bool, shift: bool, alt: bool, name: &str) -> Option<Pressed> {
    if alt {
        return None;
    }
    if !ctrl {
        return Command::ALL
            .into_iter()
            .find(|command| !shift && command.also() == Some(name))
            .map(Pressed::Command);
    }
    match (name, shift) {
        ("plus" | "KP_Add", _) => Some(Pressed::Command(Command::ZoomIn)),
        ("KP_Subtract", false) => Some(Pressed::Command(Command::ZoomOut)),
        ("KP_0", false) => Some(Pressed::Command(Command::ActualSize)),
        (name, false) => name
            .strip_prefix("KP_")
            .and_then(|digit| digit.parse::<usize>().ok())
            .filter(|digit| (1..=9).contains(digit))
            .map(|digit| Pressed::Instance(digit - 1)),
        _ => None,
    }
}

fn instance_shortcut(index: usize) -> String {
    format!("Ctrl+{}", index + 1)
}

pub fn instance_id(id: &str) -> Option<Uuid> {
    id.strip_prefix(INSTANCE)
        .and_then(|id| Uuid::parse_str(id).ok())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Showing {
    pub page: Option<Uuid>,
    pub instance: Option<Uuid>,
    pub updates: bool,
    // This copy of the app can run a Kaeso on this computer.
    pub hosts: bool,
    pub local: Option<InstallState>,
}

impl Showing {
    pub const fn offers(self, command: Command) -> bool {
        match command {
            Command::NewLocal => return self.hosts,
            Command::StartLocal => {
                return matches!(
                    self.local,
                    Some(InstallState::Stopped | InstallState::Degraded | InstallState::Unknown)
                );
            }
            Command::StopLocal | Command::RestartLocal => {
                return matches!(
                    self.local,
                    Some(InstallState::Running | InstallState::Starting | InstallState::Degraded)
                );
            }
            Command::LocalLog
            | Command::CopyApiAddress
            | Command::ShowFolder
            | Command::DeleteLocal => return self.local.is_some(),
            _ => {}
        }
        (!command.needs_page() || self.page.is_some())
            && (!command.needs_instance() || self.instance.is_some())
    }
}

pub fn build<R: Runtime>(
    app: &AppHandle<R>,
    locale: Locale,
    platform: Platform,
    instances: &[Instance],
    showing: Showing,
) -> tauri::Result<Menu<R>> {
    let item = |command: Command| {
        MenuItem::with_id(
            app,
            command.id(),
            locale.text(command.text(platform)),
            showing.offers(command),
            command.shortcut(platform),
        )
    };
    let separator = || PredefinedMenuItem::separator(app);

    let file = Submenu::with_items(
        app,
        locale.text("menu.file"),
        true,
        &[
            &item(Command::AddInstance)?,
            &item(Command::NewLocal)?,
            &item(Command::SwitchInstance)?,
            &separator()?,
            &item(Command::Print)?,
            &separator()?,
            &item(Command::Settings)?,
            &separator()?,
            &item(Command::Quit)?,
        ],
    )?;

    let edit = Submenu::with_items(
        app,
        locale.text("menu.edit"),
        true,
        &[
            &PredefinedMenuItem::cut(app, Some(&locale.text("menu.cut")))?,
            &PredefinedMenuItem::copy(app, Some(&locale.text("menu.copy")))?,
            &PredefinedMenuItem::paste(app, Some(&locale.text("menu.paste")))?,
            &separator()?,
            &PredefinedMenuItem::select_all(app, Some(&locale.text("menu.selectAll")))?,
        ],
    )?;

    let view = Submenu::with_items(
        app,
        locale.text("menu.view"),
        true,
        &[
            &item(Command::Back)?,
            &item(Command::Forward)?,
            &item(Command::Reload)?,
            &separator()?,
            &item(Command::ToggleSidebar)?,
            &separator()?,
            &item(Command::ActualSize)?,
            &item(Command::ZoomIn)?,
            &item(Command::ZoomOut)?,
            &separator()?,
            &item(Command::FullScreen)?,
        ],
    )?;

    let instance = Submenu::new(app, locale.text("menu.instance"), true)?;
    for (index, known) in instances.iter().enumerate() {
        let shortcut = (index < 9).then(|| instance_shortcut(index));
        // An ampersand in a name would otherwise mark the next letter as the item's access key.
        let name = known.name.replace('&', "&&");
        instance.append(&CheckMenuItem::with_id(
            app,
            format!("{INSTANCE}{}", known.id),
            name,
            true,
            showing.instance == Some(known.id),
            shortcut.as_deref(),
        )?)?;
    }
    if !instances.is_empty() {
        instance.append(&separator()?)?;
    }
    instance.append(&item(Command::OpenInBrowser)?)?;
    instance.append(&item(Command::CopyAddress)?)?;
    if showing.local.is_some() {
        instance.append(&separator()?)?;
        for command in [
            Command::StartLocal,
            Command::StopLocal,
            Command::RestartLocal,
        ] {
            instance.append(&item(command)?)?;
        }
        instance.append(&separator()?)?;
        for command in [
            Command::LocalLog,
            Command::CopyApiAddress,
            Command::ShowFolder,
        ] {
            instance.append(&item(command)?)?;
        }
        instance.append(&separator()?)?;
        instance.append(&item(Command::DeleteLocal)?)?;
    }

    let help = Submenu::new(app, locale.text("menu.help"), true)?;
    help.append(&item(Command::Help)?)?;
    help.append(&item(Command::GitHub)?)?;
    help.append(&separator()?)?;
    if showing.updates {
        help.append(&item(Command::Updates)?)?;
    }
    help.append(&item(Command::About)?)?;

    Menu::with_items(app, &[&file, &edit, &view, &instance, &help])
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_command_is_found_by_its_id() {
        for command in Command::ALL {
            assert_eq!(Command::of(command.id()), Some(command));
        }
        assert_eq!(Command::of("instance:1"), None);
    }

    #[test]
    fn an_instances_item_carries_its_id() {
        let id = Uuid::new_v4();
        assert_eq!(instance_id(&format!("{INSTANCE}{id}")), Some(id));
        assert_eq!(instance_id("quit"), None);
        assert_eq!(instance_id("instance:nine"), None);
    }

    #[test]
    fn no_two_commands_share_a_shortcut_and_none_takes_an_instances_number() {
        for platform in [Platform::Windows, Platform::Linux] {
            let mut seen = HashSet::new();
            for shortcut in Command::ALL
                .into_iter()
                .filter_map(|command| command.shortcut(platform))
            {
                assert!(seen.insert(shortcut), "{shortcut} is used twice");
                assert!(
                    !(1..=9).any(|n| shortcut == format!("Ctrl+{n}")),
                    "{shortcut} opens an instance"
                );
            }
        }
    }

    fn keys(shortcut: &str) -> Keys {
        let mut parts: Vec<&str> = shortcut.split('+').collect();
        let key = match parts.pop() {
            Some("Left") => 0x25,
            Some("Right") => 0x27,
            Some("=") => 0xbb,
            Some(",") => 0xbc,
            Some("-") => 0xbd,
            Some(name) => match name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
                Some(number) => 0x6f + number,
                None => name.chars().next().map_or(0, u32::from),
            },
            None => 0,
        };
        Keys {
            ctrl: parts.contains(&"Ctrl"),
            shift: parts.contains(&"Shift"),
            alt: parts.contains(&"Alt"),
            key,
            typed: Typed::default(),
        }
    }

    #[test]
    fn the_keys_of_every_shortcut_in_the_menu_run_its_command() {
        for platform in [Platform::Windows, Platform::Linux] {
            for command in Command::ALL {
                if let Some(shortcut) = command.shortcut(platform) {
                    assert_eq!(
                        pressed(keys(shortcut), platform, Locale::En),
                        Some(Pressed::Command(command)),
                        "{shortcut}"
                    );
                }
            }
        }
    }

    #[test]
    fn f5_reloads_on_both_systems_though_the_menu_shows_ctrl_r() {
        assert_eq!(
            pressed(keys("F5"), Platform::Windows, Locale::En),
            Some(Pressed::Command(Command::Reload))
        );
        assert_eq!(
            unlisted(false, false, false, "F5"),
            Some(Pressed::Command(Command::Reload))
        );
        assert_eq!(
            pressed(keys("Shift+F5"), Platform::Windows, Locale::En),
            None
        );
        assert_eq!(pressed(keys("Alt+F5"), Platform::Windows, Locale::En), None);
        assert_eq!(unlisted(false, true, false, "F5"), None);
        assert_eq!(unlisted(false, false, true, "F5"), None);
        assert_eq!(unlisted(true, false, false, "F5"), None);
    }

    #[test]
    fn on_linux_the_plus_key_and_the_number_pad_zoom_and_open_instances() {
        let ctrl = |name| unlisted(true, false, false, name);
        assert_eq!(ctrl("plus"), ZOOM_IN);
        assert_eq!(unlisted(true, true, false, "plus"), ZOOM_IN);
        assert_eq!(ctrl("KP_Add"), ZOOM_IN);
        assert_eq!(ctrl("KP_Subtract"), ZOOM_OUT);
        assert_eq!(ctrl("KP_0"), ACTUAL_SIZE);
        assert_eq!(ctrl("KP_1"), Some(Pressed::Instance(0)));
        assert_eq!(ctrl("KP_9"), Some(Pressed::Instance(8)));
    }

    #[test]
    fn on_linux_the_keys_the_menu_already_takes_and_all_others_are_left_alone() {
        for name in [
            "equal",
            "minus",
            "0",
            "1",
            "r",
            "KP_Enter",
            "KP_Multiply",
            "KP_10",
        ] {
            assert_eq!(unlisted(true, false, false, name), None, "{name}");
        }
        for name in ["plus", "KP_Add", "KP_Subtract", "KP_0", "KP_1"] {
            assert_eq!(unlisted(false, false, false, name), None, "{name}");
            assert_eq!(unlisted(true, false, true, name), None, "{name}");
        }
        assert_eq!(unlisted(true, true, false, "KP_Subtract"), None);
    }

    #[test]
    fn ctrl_and_a_number_open_one_of_the_first_nine_instances() {
        assert_eq!(
            pressed(keys("Ctrl+1"), Platform::Windows, Locale::En),
            Some(Pressed::Instance(0))
        );
        assert_eq!(
            pressed(keys("Ctrl+9"), Platform::Windows, Locale::En),
            Some(Pressed::Instance(8))
        );
        assert_eq!(
            pressed(keys("Ctrl+0"), Platform::Windows, Locale::En),
            Some(Pressed::Command(Command::ActualSize))
        );
    }

    #[test]
    fn the_number_pad_zooms_and_opens_instances_too() {
        let pad = |key| Keys {
            ctrl: true,
            shift: false,
            alt: false,
            key,
            typed: Typed::default(),
        };
        let on_windows = |key| pressed(pad(key), Platform::Windows, Locale::En);
        assert_eq!(on_windows(0x6b), Some(Pressed::Command(Command::ZoomIn)));
        assert_eq!(on_windows(0x6d), Some(Pressed::Command(Command::ZoomOut)));
        assert_eq!(
            on_windows(0x60),
            Some(Pressed::Command(Command::ActualSize))
        );
        assert_eq!(on_windows(0x63), Some(Pressed::Instance(2)));
    }

    fn on_layout(shortcut: &str, key: u32, plain: char, shifted: char) -> Option<Pressed> {
        let typed = Typed {
            plain: Some(plain),
            shifted: Some(shifted),
            with_ctrl_and_alt: false,
        };
        let keys = Keys {
            key,
            typed,
            ..keys(shortcut)
        };
        pressed(keys, Platform::Windows, Locale::En)
    }

    const ZOOM_IN: Option<Pressed> = Some(Pressed::Command(Command::ZoomIn));
    const ZOOM_OUT: Option<Pressed> = Some(Pressed::Command(Command::ZoomOut));
    const ACTUAL_SIZE: Option<Pressed> = Some(Pressed::Command(Command::ActualSize));

    #[test]
    fn plus_and_minus_zoom_where_an_american_keyboard_has_them() {
        assert_eq!(on_layout("Ctrl+=", 0xbb, '=', '+'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+Shift+=", 0xbb, '=', '+'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+-", 0xbd, '-', '_'), ZOOM_OUT);
        assert_eq!(on_layout("Ctrl+Shift+-", 0xbd, '-', '_'), ZOOM_OUT);
        assert_eq!(on_layout("Ctrl+0", 0x30, '0', ')'), ACTUAL_SIZE);
        assert_eq!(
            on_layout("Ctrl+6", 0x36, '6', '^'),
            Some(Pressed::Instance(5))
        );
    }

    #[test]
    fn plus_and_minus_zoom_where_a_german_keyboard_has_them() {
        assert_eq!(on_layout("Ctrl+=", 0xbb, '+', '*'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+Shift+=", 0xbb, '+', '*'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+-", 0xbd, '-', '_'), ZOOM_OUT);
        assert_eq!(on_layout("Ctrl+0", 0x30, '0', '='), ACTUAL_SIZE);
        assert_eq!(on_layout("Ctrl+Shift+0", 0x30, '0', '='), None);
        assert_eq!(
            on_layout("Ctrl+7", 0x37, '7', '/'),
            Some(Pressed::Instance(6))
        );
    }

    #[test]
    fn a_french_keyboards_minus_zooms_out_and_shift_makes_it_the_sixth_instance() {
        assert_eq!(on_layout("Ctrl+6", 0x36, '-', '6'), ZOOM_OUT);
        assert_eq!(
            on_layout("Ctrl+Shift+6", 0x36, '-', '6'),
            Some(Pressed::Instance(5))
        );
        assert_eq!(
            on_layout("Ctrl+Shift+1", 0x31, '&', '1'),
            Some(Pressed::Instance(0))
        );
        assert_eq!(on_layout("Ctrl+Shift+1", 0x31, '1', '!'), None);
        assert_eq!(on_layout("Ctrl+=", 0xbb, '=', '+'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+Shift+=", 0xbb, '=', '+'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+0", 0x30, 'à', '0'), ACTUAL_SIZE);
        assert_eq!(
            on_layout("Ctrl+1", 0x31, '&', '1'),
            Some(Pressed::Instance(0))
        );
        assert_eq!(
            on_layout("Ctrl+8", 0x38, '_', '8'),
            Some(Pressed::Instance(7))
        );
    }

    #[test]
    fn a_czech_keyboards_equals_zooms_in_though_shift_makes_it_a_percent_sign() {
        assert_eq!(on_layout("Ctrl+=", 0xbb, '=', '%'), ZOOM_IN);
        assert_eq!(on_layout("Ctrl+Shift+=", 0xbb, '=', '%'), None);
        assert_eq!(on_layout("Ctrl+1", 0x31, '+', '1'), ZOOM_IN);
        assert_eq!(
            on_layout("Ctrl+Shift+1", 0x31, '+', '1'),
            Some(Pressed::Instance(0))
        );
    }

    #[test]
    fn caps_lock_on_an_older_french_keyboard_swaps_six_and_minus() {
        assert_eq!(
            on_layout("Ctrl+6", 0x36, '6', '-'),
            Some(Pressed::Instance(5))
        );
        assert_eq!(on_layout("Ctrl+Shift+6", 0x36, '6', '-'), ZOOM_OUT);
    }

    #[test]
    fn a_swiss_keyboards_one_opens_the_first_instance_though_shift_makes_it_a_plus() {
        assert_eq!(
            on_layout("Ctrl+1", 0x31, '1', '+'),
            Some(Pressed::Instance(0))
        );
        assert_eq!(on_layout("Ctrl+Shift+1", 0x31, '1', '+'), ZOOM_IN);
    }

    #[test]
    fn a_key_that_types_a_letter_with_alt_gr_stays_with_the_page() {
        let with = |with_ctrl_and_alt| Keys {
            typed: Typed {
                plain: Some('o'),
                shifted: Some('O'),
                with_ctrl_and_alt,
            },
            ..keys("Ctrl+Alt+O")
        };
        assert_eq!(pressed(with(true), Platform::Windows, Locale::En), None);
        assert_eq!(
            pressed(with(false), Platform::Windows, Locale::En),
            Some(Pressed::Command(Command::OpenInBrowser))
        );
    }

    #[test]
    fn alt_and_a_menus_underlined_letter_open_it_in_every_language() {
        let opened = |shortcut, locale| pressed(keys(shortcut), Platform::Windows, locale);
        assert_eq!(opened("Alt+F", Locale::En), Some(Pressed::Menu('F')));
        assert_eq!(opened("Alt+H", Locale::En), Some(Pressed::Menu('H')));
        assert_eq!(opened("Alt+D", Locale::De), Some(Pressed::Menu('D')));
        assert_eq!(opened("Alt+A", Locale::De), Some(Pressed::Menu('A')));
        assert_eq!(opened("Alt+F", Locale::De), None);
        assert_eq!(opened("Alt+V", Locale::ZhCn), Some(Pressed::Menu('V')));
        assert_eq!(opened("F10", Locale::ZhCn), Some(Pressed::MenuBar));
        for locale in Locale::ALL {
            let keys: HashSet<char> = access_keys(locale).collect();
            assert_eq!(keys.len(), TITLES.len(), "{}", locale.tag());
        }
    }

    #[test]
    fn every_item_of_a_menu_has_an_access_key_of_its_own_in_every_language() {
        let menus: [&[&str]; 6] = [
            &[
                "menu.addInstance",
                "menu.switchInstance",
                "menu.print",
                "menu.settings",
                "menu.quit",
            ],
            &[
                "menu.addInstance",
                "menu.switchInstance",
                "menu.print",
                "menu.settings",
                "menu.exit",
            ],
            &["menu.cut", "menu.copy", "menu.paste", "menu.selectAll"],
            &[
                "menu.back",
                "menu.forward",
                "menu.reload",
                "menu.toggleSidebar",
                "menu.actualSize",
                "menu.zoomIn",
                "menu.zoomOut",
                "menu.fullScreen",
            ],
            &["menu.openInBrowser", "menu.copyAddress"],
            &[
                "menu.help.docs",
                "menu.help.github",
                "menu.help.updates",
                "menu.help.about",
            ],
        ];
        for locale in Locale::ALL {
            for menu in menus {
                let keys: HashSet<char> = menu
                    .iter()
                    .filter_map(|item| {
                        let text = locale.text(item);
                        let (_, marked) = text.split_once('&')?;
                        marked.chars().next().map(|key| key.to_ascii_uppercase())
                    })
                    .collect();
                assert_eq!(keys.len(), menu.len(), "{menu:?} in {}", locale.tag());
            }
        }
    }

    #[test]
    fn keys_that_are_no_shortcut_stay_with_the_page() {
        for other in [
            "Ctrl+K",
            "Ctrl+C",
            "Ctrl+Shift+1",
            "Alt+1",
            "O",
            "Shift+F11",
            "Ctrl+Q",
            "Alt+K",
            "Ctrl+Alt+F",
            "Shift+F10",
        ] {
            assert_eq!(
                pressed(keys(other), Platform::Windows, Locale::En),
                None,
                "{other}"
            );
        }
        let tab = Keys {
            ctrl: true,
            shift: false,
            alt: false,
            key: 0x09,
            typed: Typed::default(),
        };
        assert_eq!(pressed(tab, Platform::Windows, Locale::En), None);
    }

    #[test]
    fn what_acts_on_a_page_is_offered_only_while_one_is_in_front() {
        let id = Uuid::new_v4();
        let selector = Showing {
            page: None,
            instance: None,
            updates: false,
            hosts: true,
            local: None,
        };
        let problem = Showing {
            instance: Some(id),
            ..selector
        };
        let page = Showing {
            page: Some(id),
            local: Some(InstallState::Degraded),
            ..problem
        };
        assert!(!selector.offers(Command::Print));
        assert!(!selector.offers(Command::Reload));
        assert!(selector.offers(Command::SwitchInstance));
        assert!(!problem.offers(Command::ZoomIn));
        assert!(problem.offers(Command::Reload));
        assert!(Command::ALL.into_iter().all(|command| page.offers(command)));
    }

    #[test]
    fn each_system_closes_the_app_its_own_way() {
        assert_eq!(Command::Quit.shortcut(Platform::Linux), Some("Ctrl+Q"));
        assert_eq!(Command::Quit.shortcut(Platform::Windows), None);
        assert_eq!(
            Locale::En.text(Command::Quit.text(Platform::Windows)),
            "E&xit"
        );
        assert_eq!(
            Locale::En.text(Command::Quit.text(Platform::Linux)),
            "&Quit"
        );
    }

    #[test]
    fn every_command_has_its_words_in_every_language() {
        for locale in Locale::ALL {
            for platform in [Platform::Windows, Platform::Linux] {
                for command in Command::ALL {
                    assert!(
                        locale.catalog().contains_key(command.text(platform)),
                        "{:?} in {}",
                        command,
                        locale.tag()
                    );
                }
            }
        }
    }

    #[test]
    fn the_menu_offers_what_an_install_on_this_computer_can_do_now() {
        let with = |local| Showing {
            page: None,
            instance: None,
            updates: false,
            hosts: true,
            local,
        };
        let all = [
            Command::StartLocal,
            Command::StopLocal,
            Command::RestartLocal,
            Command::LocalLog,
            Command::CopyApiAddress,
            Command::ShowFolder,
            Command::DeleteLocal,
        ];
        let offered = |state| all.map(|command| with(state).offers(command));
        assert_eq!(offered(None), [false; 7]);
        assert_eq!(
            offered(Some(InstallState::Running)),
            [false, true, true, true, true, true, true]
        );
        assert_eq!(
            offered(Some(InstallState::Stopped)),
            [true, false, false, true, true, true, true]
        );
        assert_eq!(offered(Some(InstallState::Degraded)), [true; 7]);
        assert!(with(None).offers(Command::NewLocal));
        let without = Showing {
            hosts: false,
            ..with(None)
        };
        assert!(!without.offers(Command::NewLocal));
    }
}
