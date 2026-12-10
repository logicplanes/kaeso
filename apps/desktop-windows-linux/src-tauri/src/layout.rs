#[cfg(target_os = "linux")]
use tauri::LogicalSize;
use tauri::webview::WebviewBuilder;
use tauri::{LogicalPosition, Webview, Window, Wry};

// Every web view of the window sits at its own bounds, on Linux in one GtkFixed under the menu bar, so the
// one in front is the only one shown.
pub fn bring_front(shown: &Webview, others: &[Webview]) {
    for other in others {
        let _ = other.hide();
    }
    let _ = shown.show();
    let _ = shown.set_focus();
}

// A web view that follows the window keeps the share of the room it was created with. On Linux the room is
// the GtkFixed under the menu bar, which Tauri measures like this; a web view created at the window's inner
// size would stay a menu bar taller than the room and lose its bottom edge.
#[cfg(target_os = "linux")]
pub fn add_child(window: &Window, builder: WebviewBuilder<Wry>) -> tauri::Result<Webview> {
    let (sender, created) = std::sync::mpsc::channel();
    let target = window.clone();
    // GTK may only be touched on the main thread, and an instance's page is created from a task. Measuring and
    // creating in one turn of it keeps a layout pass, such as a resize or a maximize, from coming in between.
    window.run_on_main_thread(move || {
        let page = measure(&target)
            .and_then(|room| target.add_child(builder, LogicalPosition::new(0.0, 0.0), room));
        let _ = sender.send(page);
    })?;
    created
        .recv()
        .map_err(|_| tauri::Error::FailedToReceiveMessage)?
}

#[cfg(target_os = "linux")]
fn measure(window: &Window) -> tauri::Result<LogicalSize<f64>> {
    use gtk::prelude::{ContainerExt, ObjectExt, WidgetExt};

    let inner = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    let children = window.default_vbox()?.children();
    let is_room = |child: &gtk::Widget| child.type_().name() == ROOM;
    // GTK gives a container it hasn't laid out yet 1×1.
    if let Some(allocation) = children
        .iter()
        .find(|child| is_room(child))
        .map(WidgetExt::allocation)
        && allocation.width() > 1
        && allocation.height() > 1
    {
        return Ok(LogicalSize::new(
            f64::from(allocation.width()),
            f64::from(allocation.height()),
        ));
    }
    let others: i32 = children
        .iter()
        .filter(|child| !is_room(child))
        .map(|child| child.preferred_height().0)
        .sum();
    Ok(LogicalSize::new(
        inner.width,
        (inner.height - f64::from(others)).max(1.0),
    ))
}

// The GtkFixed subclass tauri-runtime-wry puts the web views in, by its GType name.
#[cfg(target_os = "linux")]
const ROOM: &str = "TauriWebviewContainer";

#[cfg(not(target_os = "linux"))]
pub fn add_child(window: &Window, builder: WebviewBuilder<Wry>) -> tauri::Result<Webview> {
    let room = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    window.add_child(builder, LogicalPosition::new(0.0, 0.0), room)
}
