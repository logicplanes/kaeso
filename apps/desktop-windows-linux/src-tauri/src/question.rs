use tauri::{AppHandle, Manager, Window};

pub struct Question {
    pub title: String,
    pub body: String,
    // Changes nothing, and is what Enter presses when somebody answers without reading.
    pub stay: String,
    pub act: String,
}

// Only the button that names the act is a yes. tauri-plugin-dialog doesn't tell its second button from a question that was
// dismissed, so each system is asked in its own way here.
pub fn ask(
    app: &AppHandle,
    window: &str,
    question: Question,
    then: impl FnOnce(bool) + Send + 'static,
) {
    let parent = app.get_window(window);
    let _ = app.run_on_main_thread(move || show(parent.as_ref(), question, then));
}

#[cfg(target_os = "linux")]
fn show(parent: Option<&Window>, question: Question, then: impl FnOnce(bool) + 'static) {
    use gtk::prelude::{DialogExt, GtkWindowExt, MessageDialogExt, WidgetExt};
    use gtk::{ButtonsType, DialogFlags, MessageDialog, MessageType, ResponseType};

    let parent = parent.and_then(|window| window.gtk_window().ok());
    let dialog = MessageDialog::new(
        parent.as_ref(),
        DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
        MessageType::Warning,
        ButtonsType::None,
        &question.title,
    );
    dialog.set_title(&question.title);
    dialog.set_secondary_text(Some(&question.body));
    dialog.add_button(&question.stay, ResponseType::Cancel);
    dialog.add_button(&question.act, ResponseType::Accept);
    dialog.set_default_response(ResponseType::Cancel);
    // Closing the dialog answers once more, so the first answer is the one that counts.
    let then = std::cell::Cell::new(Some(then));
    dialog.connect_response(move |dialog, answer| {
        let first = then.take();
        dialog.close();
        if let Some(then) = first {
            then(agrees(answer));
        }
    });
    dialog.show_all();
}

// Escape and the close button answer with `DeleteEvent`.
#[cfg(target_os = "linux")]
fn agrees(answer: gtk::ResponseType) -> bool {
    answer == gtk::ResponseType::Accept
}

#[cfg(windows)]
fn show(parent: Option<&Window>, question: Question, then: impl FnOnce(bool) + Send + 'static) {
    use rfd::{AsyncMessageDialog, MessageButtons, MessageLevel};

    let Question {
        title,
        body,
        stay,
        act,
    } = question;
    let dialog = AsyncMessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(title)
        .set_description(body)
        // Windows makes the first button the default one.
        .set_buttons(MessageButtons::OkCancelCustom(stay, act.clone()));
    let dialog = match parent {
        Some(parent) => dialog.set_parent(parent),
        None => dialog,
    };
    let answer = dialog.show();
    tauri::async_runtime::spawn(async move { then(agrees(&answer.await, &act)) });
}

#[cfg(windows)]
fn agrees(answer: &rfd::MessageDialogResult, act: &str) -> bool {
    matches!(answer, rfd::MessageDialogResult::Custom(pressed) if pressed == act)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_question_that_was_dismissed_is_no_yes() {
        use gtk::ResponseType;

        assert!(agrees(ResponseType::Accept));
        for answer in [
            ResponseType::Cancel,
            ResponseType::DeleteEvent,
            ResponseType::Close,
            ResponseType::None,
        ] {
            assert!(!agrees(answer), "{answer:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_question_that_was_dismissed_is_no_yes() {
        use rfd::MessageDialogResult;

        let pressed = |label: &str| MessageDialogResult::Custom(label.to_owned());
        assert!(agrees(&pressed("Open"), "Open"));
        for answer in [
            pressed("Cancel"),
            MessageDialogResult::Cancel,
            MessageDialogResult::No,
            MessageDialogResult::Ok,
        ] {
            assert!(!agrees(&answer, "Open"), "{answer:?}");
        }
    }
}
