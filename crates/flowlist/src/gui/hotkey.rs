//! A system-wide capture shortcut.
//!
//! GPUI has no global-shortcut API of its own. On macOS the smallest stable
//! route is Carbon's `RegisterEventHotKey`, which keeps working while another
//! app has focus and needs no Accessibility permission (unlike NSEvent global
//! monitors). On Windows a dedicated thread calls `RegisterHotKey` and pumps
//! its own message queue for `WM_HOTKEY`. In both cases the callback only
//! posts to a channel; the actual window work happens on GPUI's foreground
//! thread.
//!
//! Other platforms report "not available" and keep the in-window capture bar.

/// Control + Option + Space, the quick-entry chord.
#[cfg(any(target_os = "macos", test))]
const CAPTURE_KEY_CODE: u32 = 49; // kVK_Space
#[cfg(any(target_os = "macos", test))]
const CAPTURE_MODIFIERS: u32 = 0x1000 | 0x0800; // controlKey | optionKey

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::c_void;
    use std::sync::Mutex;

    use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

    type OSStatus = i32;
    type EventHandlerRef = *mut c_void;
    type EventHotKeyRef = *mut c_void;
    type EventTargetRef = *mut c_void;

    #[repr(C)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    type EventHandler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> OSStatus;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> EventTargetRef;
        fn InstallEventHandler(
            target: EventTargetRef,
            handler: Option<EventHandler>,
            num_types: usize,
            types: *const EventTypeSpec,
            user_data: *mut c_void,
            out_ref: *mut EventHandlerRef,
        ) -> OSStatus;
        fn RegisterEventHotKey(
            key_code: u32,
            modifiers: u32,
            hot_key_id: EventHotKeyId,
            target: EventTargetRef,
            options: u32,
            out_ref: *mut EventHotKeyRef,
        ) -> OSStatus;
    }

    /// `kEventClassKeyboard` / `kEventHotKeyPressed`.
    const KEYBOARD_EVENT: EventTypeSpec = EventTypeSpec {
        event_class: u32::from_be_bytes(*b"keyb"),
        event_kind: 5,
    };

    static CAPTURE_REQUESTS: Mutex<Option<UnboundedSender<()>>> = Mutex::new(None);

    extern "C" fn on_hot_key(
        _call: *mut c_void,
        _event: *mut c_void,
        _user_data: *mut c_void,
    ) -> OSStatus {
        if let Ok(sender) = CAPTURE_REQUESTS.lock()
            && let Some(sender) = sender.as_ref()
        {
            // A closed receiver just means the app is shutting down.
            let _ = sender.unbounded_send(());
        }
        0
    }

    pub(super) fn register() -> Option<UnboundedReceiver<()>> {
        let (sender, receiver) = unbounded();
        *CAPTURE_REQUESTS.lock().ok()? = Some(sender);
        // The refs are intentionally dropped: the registrations live for the
        // life of the process, and macOS removes them on exit.
        let mut handler_ref: EventHandlerRef = std::ptr::null_mut();
        let mut hot_key_ref: EventHotKeyRef = std::ptr::null_mut();
        let signature = EventHotKeyId {
            signature: u32::from_be_bytes(*b"FLST"),
            id: 1,
        };
        unsafe {
            let target = GetApplicationEventTarget();
            let status = InstallEventHandler(
                target,
                Some(on_hot_key),
                1,
                &KEYBOARD_EVENT,
                std::ptr::null_mut(),
                &mut handler_ref,
            );
            if status != 0 {
                eprintln!("flowlist: could not install the capture hotkey handler ({status})");
                *CAPTURE_REQUESTS.lock().ok()? = None;
                return None;
            }
            let status = RegisterEventHotKey(
                super::CAPTURE_KEY_CODE,
                super::CAPTURE_MODIFIERS,
                signature,
                target,
                0,
                &mut hot_key_ref,
            );
            if status != 0 {
                eprintln!("flowlist: could not register the capture hotkey ({status})");
                *CAPTURE_REQUESTS.lock().ok()? = None;
                return None;
            }
        }
        Some(receiver)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::sync::mpsc;

    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_SPACE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    const HOTKEY_ID: i32 = 1;

    pub(super) fn register() -> Option<UnboundedReceiver<()>> {
        let (sender, receiver) = unbounded();
        // RegisterHotKey needs a thread with a message queue and posts
        // WM_HOTKEY to that thread, so keep a dedicated one alive. The ready
        // channel makes registration synchronous for the caller.
        let (ready_tx, ready_rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("flowlist-hotkey".into())
            .spawn(move || {
                let registered = unsafe {
                    RegisterHotKey(
                        None,
                        HOTKEY_ID,
                        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                        VK_SPACE.0 as u32,
                    )
                };
                let ok = registered.is_ok();
                let _ = ready_tx.send(ok);
                if !ok {
                    eprintln!(
                        "flowlist: could not register Ctrl+Alt+Space; it may already be in use"
                    );
                    return;
                }
                loop {
                    let mut message = MSG::default();
                    let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
                    if result.0 <= 0 {
                        break;
                    }
                    if message.message == WM_HOTKEY && message.wParam.0 as i32 == HOTKEY_ID {
                        if sender.unbounded_send(()).is_err() {
                            break;
                        }
                    }
                }
                unsafe {
                    let _ = UnregisterHotKey(None, HOTKEY_ID);
                }
            })
            .ok()?;
        match ready_rx.recv() {
            Ok(true) => Some(receiver),
            _ => None,
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use futures::channel::mpsc::UnboundedReceiver;

    pub(super) fn register() -> Option<UnboundedReceiver<()>> {
        None
    }
}

/// Register the capture shortcut. Returns a stream that yields once for every
/// press, or `None` when this platform has no global-shortcut support.
pub fn register() -> Option<futures::channel::mpsc::UnboundedReceiver<()>> {
    platform::register()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shortcut_is_control_option_space() {
        assert_eq!(super::CAPTURE_KEY_CODE, 49);
        assert_eq!(super::CAPTURE_MODIFIERS, 0x1800);
    }
}
