pub use system::{progress, show};

// The systems' own services, called directly: the notification plugin would bring a second D-Bus library on Linux, and
// neither GTK's nor Tauri's progress reaches a dock without a library few systems have.
#[cfg(target_os = "linux")]
mod system {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    use gtk::gio::{
        self, BusType, Cancellable, DBusCallFlags, DBusConnection, DBusSignalFlags,
        SignalSubscription,
    };
    use gtk::glib::{Variant, VariantTy, variant::ToVariant};
    use tauri::AppHandle;

    const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
    const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
    // The names of the desktop file and the icon that the deb and the rpm install.
    const DESKTOP_ENTRY: &str = "Kaeso";
    const ICON: &str = "kaeso-desktop";

    thread_local! {
        // Dropping the subscription would end it.
        static BUS: RefCell<Option<(DBusConnection, SignalSubscription)>> = const { RefCell::new(None) };
        static SHOWN: Cell<Option<u32>> = const { Cell::new(None) };
    }

    // The bus is GTK's, which only the main thread may ask.
    fn on_the_bus(app: &AppHandle, act: impl FnOnce(&AppHandle, &DBusConnection) + Send + 'static) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let known = BUS.with_borrow(|known| known.as_ref().map(|(bus, _)| bus.clone()));
            if let Some(bus) = known {
                return act(&handle, &bus);
            }
            gio::bus_get(BusType::Session, None::<&Cancellable>, move |bus| {
                let Ok(bus) = bus else { return };
                BUS.set(Some((bus.clone(), listen(&handle, &bus))));
                act(&handle, &bus);
            });
        });
    }

    fn listen(app: &AppHandle, bus: &DBusConnection) -> SignalSubscription {
        let app = app.clone();
        bus.subscribe_to_signal(
            Some(NOTIFICATIONS),
            Some(NOTIFICATIONS),
            Some("ActionInvoked"),
            Some(NOTIFICATIONS_PATH),
            None,
            DBusSignalFlags::NONE,
            move |signal| {
                let pressed = signal.parameters.get::<(u32, String)>();
                let pressed = pressed.map(|(id, _)| id);
                if pressed.is_some() && pressed == SHOWN.get() {
                    crate::app::bring_forward(&app);
                }
            },
        )
    }

    pub fn show(app: &AppHandle, title: String, body: String) {
        on_the_bus(app, move |_, bus| {
            let hints = HashMap::from([("desktop-entry", DESKTOP_ENTRY.to_variant())]);
            let notification = (
                "Kaeso",
                SHOWN.get().unwrap_or(0),
                ICON,
                title,
                body,
                vec!["default".to_owned(), String::new()],
                hints,
                -1_i32,
            );
            bus.call(
                Some(NOTIFICATIONS),
                NOTIFICATIONS_PATH,
                NOTIFICATIONS,
                "Notify",
                Some(&notification.to_variant()),
                VariantTy::new("(u)").ok(),
                DBusCallFlags::NONE,
                -1,
                None::<&Cancellable>,
                |answer| {
                    if let Some((id,)) = answer.ok().and_then(|answer| answer.get::<(u32,)>()) {
                        SHOWN.set(Some(id));
                    }
                },
            );
        });
    }

    // The signal the docks of KDE Plasma and Ubuntu listen for.
    pub fn progress(app: &AppHandle, progress: Option<Option<u64>>) {
        on_the_bus(app, move |_, bus| {
            let _ = bus.emit_signal(
                None,
                "/app/kaeso/desktop",
                "com.canonical.Unity.LauncherEntry",
                "Update",
                Some(&launcher(progress)),
            );
        });
    }

    fn launcher(progress: Option<Option<u64>>) -> Variant {
        let share = progress.flatten();
        let shown = share.unwrap_or(0).min(100);
        let shown = f64::from(u32::try_from(shown).unwrap_or(100)) / 100.0;
        let properties = HashMap::from([
            ("progress", shown.to_variant()),
            ("progress-visible", share.is_some().to_variant()),
        ]);
        (format!("application://{DESKTOP_ENTRY}.desktop"), properties).to_variant()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_dock_hears_the_share_and_only_while_there_is_one() {
            let said = |progress| {
                let (entry, properties) = launcher(progress)
                    .get::<(String, HashMap<String, Variant>)>()
                    .unwrap();
                assert_eq!(entry, "application://Kaeso.desktop");
                (
                    properties["progress"].get::<f64>().unwrap(),
                    properties["progress-visible"].get::<bool>().unwrap(),
                )
            };
            assert_eq!(said(Some(Some(35))), (0.35, true));
            assert_eq!(said(Some(None)), (0.0, false));
            assert_eq!(said(None), (0.0, false));
        }
    }
}

#[cfg(windows)]
mod system {
    use std::sync::{Mutex, PoisonError};

    use tauri::window::{ProgressBarState, ProgressBarStatus};
    use tauri::{AppHandle, Manager};
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{
        ToastNotification, ToastNotificationManager, ToastTemplateType,
    };
    use windows::core::HSTRING;

    // Windows tells a notification that it was pressed only while the app still has it.
    static SHOWN: Mutex<Option<ToastNotification>> = Mutex::new(None);

    pub fn show(app: &AppHandle, title: String, body: String) {
        if let Ok(shown) = toast(app, &title, &body) {
            *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(shown);
        }
    }

    fn toast(app: &AppHandle, title: &str, body: &str) -> windows::core::Result<ToastNotification> {
        let content = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
        let lines = content.GetElementsByTagName(&HSTRING::from("text"))?;
        for (place, text) in [(0, title), (1, body)] {
            let text = content.CreateTextNode(&HSTRING::from(text))?;
            lines.Item(place)?.AppendChild(&text)?;
        }
        let toast = ToastNotification::CreateToastNotification(&content)?;
        let handle = app.clone();
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            crate::app::bring_forward(&handle);
            Ok(())
        }))?;
        // The installer gives the app's shortcut this id, by which Windows knows whose notification it is.
        let id = HSTRING::from(app.config().identifier.as_str());
        ToastNotificationManager::CreateToastNotifierWithId(&id)?.Show(&toast)?;
        Ok(toast)
    }

    pub fn progress(app: &AppHandle, progress: Option<Option<u64>>) {
        let Some(window) = app.get_window("main") else {
            return;
        };
        let status = match progress {
            None => ProgressBarStatus::None,
            Some(None) => ProgressBarStatus::Indeterminate,
            Some(Some(_)) => ProgressBarStatus::Normal,
        };
        let _ = window.set_progress_bar(ProgressBarState {
            status: Some(status),
            progress: progress.flatten(),
        });
    }
}
