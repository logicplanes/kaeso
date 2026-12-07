use tauri::Webview;

// WebKitGTK packs every web view of a window into one column, side by side. The app shows one at a
// time, so on Linux the web views move into a GtkStack, which gives the one in front the whole window.
#[cfg(target_os = "linux")]
pub fn bring_front(shown: &Webview, _others: &[Webview]) {
    use gtk::prelude::{BoxExt, Cast, ContainerExt, StackExt, WidgetExt};

    let _ = shown.with_webview(|platform| {
        let page: gtk::Widget = platform.inner().upcast();
        let Some(parent) = page.parent() else { return };
        let stack = match parent.downcast::<gtk::Stack>() {
            Ok(stack) => stack,
            Err(parent) => {
                let Ok(column) = parent.downcast::<gtk::Box>() else {
                    return;
                };
                let stack = column
                    .children()
                    .into_iter()
                    .find_map(|child| child.downcast::<gtk::Stack>().ok())
                    .unwrap_or_else(|| {
                        let stack = gtk::Stack::new();
                        column.pack_start(&stack, true, true, 0);
                        stack.show();
                        stack
                    });
                column.remove(&page);
                stack.add(&page);
                stack
            }
        };
        page.show();
        stack.set_visible_child(&page);
        page.grab_focus();
    });
}

#[cfg(not(target_os = "linux"))]
pub fn bring_front(shown: &Webview, others: &[Webview]) {
    for other in others {
        let _ = other.hide();
    }
    let _ = shown.show();
    let _ = shown.set_focus();
}
