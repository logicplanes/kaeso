use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};
use uuid::Uuid;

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
    Help,
    GitHub,
    Updates,
    About,
}

impl Command {
    pub const ALL: [Self; 19] = [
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: u32,
}

impl Keys {
    // The names the shortcuts above are written in, for Windows' virtual-key codes.
    fn shortcut(self) -> Option<String> {
        let key = match self.key {
            0x25 => "Left".to_owned(),
            0x27 => "Right".to_owned(),
            0x30..=0x39 | 0x41..=0x5a => char::from_u32(self.key)?.to_string(),
            // The number pad's digits, plus and minus do what the same keys of the main block do.
            0x60..=0x69 => (self.key - 0x60).to_string(),
            0x70..=0x7b => format!("F{}", self.key - 0x6f),
            0x6b | 0xbb => "=".to_owned(),
            0xbc => ",".to_owned(),
            0x6d | 0xbd => "-".to_owned(),
            _ => return None,
        };
        let held = [
            (self.ctrl, "Ctrl+"),
            (self.shift, "Shift+"),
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
    if let Some(command) = Command::ALL
        .into_iter()
        .find(|command| command.shortcut(platform) == Some(shortcut.as_str()))
    {
        return Some(Pressed::Command(command));
    }
    (0..9)
        .find(|index| shortcut == instance_shortcut(*index))
        .map(Pressed::Instance)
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
}

impl Showing {
    pub const fn offers(self, command: Command) -> bool {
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
        };
        let problem = Showing {
            instance: Some(id),
            ..selector
        };
        let page = Showing {
            page: Some(id),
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
            "Exit"
        );
        assert_eq!(Locale::En.text(Command::Quit.text(Platform::Linux)), "Quit");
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
}
