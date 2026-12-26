//! What winit 0.30 and `window_clipboard` lack on iOS.
#![allow(unsafe_code)]

use crate::core::{self, theme};

use objc2::rc::Retained;
use objc2_foundation::{MainThreadMarker, NSObjectProtocol, NSString};
use objc2_ui_kit::{UIApplication, UIPasteboard, UIView, UIWindowScene};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use std::sync::Mutex;

static QUEUE: Mutex<Vec<Injected>> = Mutex::new(Vec::new());

pub(crate) enum Injected {
    Event(core::Event),
    Theme(theme::Mode),
}

/// Delivers an event to every open window, as if winit had produced it. Call
/// it on the main thread, where the event loop then runs before it waits again.
pub fn send_event(event: core::Event) {
    push(Injected::Event(event));
}

/// Reports the system's light or dark mode, which iced then exposes through
/// `system::theme_changes`. Call it on the main thread, like [`send_event`].
pub fn set_system_theme(mode: theme::Mode) {
    push(Injected::Theme(mode));
}

fn push(injected: Injected) {
    QUEUE.lock().expect("Lock iOS event queue").push(injected);
}

pub(crate) fn drain() -> Vec<Injected> {
    std::mem::take(&mut *QUEUE.lock().expect("Lock iOS event queue"))
}

/// Shows the window in the app's scene. Apps built with the iOS 27 SDK have to
/// use scenes, and winit creates windows without one.
pub(crate) fn attach_to_scene(window: &Window) {
    let Ok(RawWindowHandle::UiKit(handle)) =
        window.window_handle().map(|handle| handle.as_raw())
    else {
        return;
    };
    let main_thread = MainThreadMarker::new()
        .expect("the event loop runs on the main thread");

    // SAFETY: the handle holds winit's view, which lives as long as the window.
    let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };
    let app = UIApplication::sharedApplication(main_thread);
    let scenes = unsafe { app.connectedScenes() };
    let scene = scenes
        .iter()
        .find(|scene| scene.is_kind_of::<UIWindowScene>());

    if let (Some(ui_window), Some(scene)) = (view.window(), scene) {
        // SAFETY: the class was checked above.
        let scene =
            unsafe { &*std::ptr::from_ref(scene).cast::<UIWindowScene>() };
        unsafe { ui_window.setWindowScene(Some(scene)) };
        ui_window.makeKeyAndVisible();
    } else {
        log::error!("The window has no scene and stays hidden");
    }
}

/// Reads text from the clipboard.
pub(crate) fn read_clipboard() -> Option<String> {
    // SAFETY: the general pasteboard always exists.
    let text: Option<Retained<NSString>> =
        unsafe { UIPasteboard::generalPasteboard().string() };

    text.map(|text| text.to_string())
}

/// Replaces the clipboard with text.
pub(crate) fn write_clipboard(text: &str) {
    let text = NSString::from_str(text);

    // SAFETY: as above.
    unsafe { UIPasteboard::generalPasteboard().setString(Some(&text)) };
}
