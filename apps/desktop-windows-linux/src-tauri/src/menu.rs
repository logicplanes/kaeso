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

pub fn build<R: Runtime>(
    app: &AppHandle<R>,
    locale: Locale,
    platform: Platform,
    instances: &[Instance],
    showing: Showing,
) -> tauri::Result<Menu<R>> {
    let item = |command: Command| {
        let enabled = (!command.needs_page() || showing.page.is_some())
            && (!command.needs_instance() || showing.instance.is_some());
        MenuItem::with_id(
            app,
            command.id(),
            locale.text(command.text(platform)),
            enabled,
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
        let shortcut = (index < 9).then(|| format!("Ctrl+{}", index + 1));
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
