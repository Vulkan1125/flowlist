//! One-shot current-location lookup through CoreLocation.
//!
//! The permission prompt appears only when the user asks for their location.
//! The delegate sends a single `Geo` (or a readable refusal) back through a
//! oneshot, so the UI can stay in GPUI and the manager never runs in the
//! background.

use std::sync::Mutex;

use flowlist_core::model::tag::Geo;
use futures::channel::oneshot;

type Reply = Result<Geo, String>;

static SENDER: Mutex<Option<oneshot::Sender<Reply>>> = Mutex::new(None);
/// The live manager and its weak delegate, retained for the process.
static MANAGER: Mutex<usize> = Mutex::new(0);
static DELEGATE: Mutex<usize> = Mutex::new(0);

/// Ask for one location fix. Returns `None` when a request is already running.
#[cfg(target_os = "macos")]
pub(super) fn request() -> Option<oneshot::Receiver<Reply>> {
    let (sender, receiver) = oneshot::channel();
    {
        let mut slot = SENDER.lock().ok()?;
        if slot.is_some() {
            return None;
        }
        *slot = Some(sender);
    }
    if unsafe { start() } {
        Some(receiver)
    } else {
        finish(Err("Location Services are not available".to_string()));
        None
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn request() -> Option<oneshot::Receiver<Reply>> {
    None
}

fn finish(result: Reply) {
    if let Ok(mut slot) = SENDER.lock()
        && let Some(sender) = slot.take()
    {
        let _ = sender.send(result);
    }
}

#[cfg(target_os = "macos")]
unsafe fn start() -> bool {
    use objc::declare::ClassDecl;
    use objc::runtime::{Object, Protocol, Sel};
    use objc::{class, msg_send, sel, sel_impl};

    #[link(name = "CoreLocation", kind = "framework")]
    unsafe extern "C" {}

    extern "C" fn did_update(
        manager: &Object,
        _: Sel,
        _: *mut Object,
        locations: *mut Object,
    ) {
        unsafe {
            if locations.is_null() {
                return;
            }
            let count: usize = msg_send![locations, count];
            if count == 0 {
                return;
            }
            let location: *mut Object = msg_send![locations, lastObject];
            if location.is_null() {
                return;
            }
            let coordinate: Coordinate = msg_send![location, coordinate];
            let _: () = msg_send![manager, stopUpdatingLocation];
            finish(Ok(Geo {
                lat: coordinate.latitude,
                lon: coordinate.longitude,
            }));
        }
    }

    extern "C" fn did_fail(_: &Object, _: Sel, manager: *mut Object, _: *mut Object) {
        unsafe {
            if !manager.is_null() {
                let _: () = msg_send![manager, stopUpdatingLocation];
            }
        }
        finish(Err(
            "Could not get your location. Check System Settings → Privacy & Security → Location Services."
                .to_string(),
        ));
    }

    extern "C" fn authorization_changed(manager: &Object, _: Sel, _manager: *mut Object) {
        unsafe {
            let status: i64 = msg_send![manager, authorizationStatus];
            match status {
                3 | 4 => {
                    let _: () = msg_send![manager, startUpdatingLocation];
                }
                1 | 2 => finish(Err(
                    "Location access was denied. Enable Flowlist in System Settings → Privacy & Security → Location Services."
                        .to_string(),
                )),
                _ => {}
            }
        }
    }

    extern "C" fn legacy_authorization(
        manager: &Object,
        _: Sel,
        _manager: *mut Object,
        status: i64,
    ) {
        unsafe {
            match status {
                3 | 4 => {
                    let _: () = msg_send![manager, startUpdatingLocation];
                }
                1 | 2 => finish(Err(
                    "Location access was denied. Enable Flowlist in System Settings → Privacy & Security → Location Services."
                        .to_string(),
                )),
                _ => {}
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Coordinate {
        latitude: f64,
        longitude: f64,
    }

    let bundle: *mut Object = msg_send![class!(NSBundle), mainBundle];
    let key: *mut Object = msg_send![
        class!(NSString),
        stringWithUTF8String: b"NSLocationWhenInUseUsageDescription\0".as_ptr()
    ];
    let description: *mut Object = if bundle.is_null() || key.is_null() {
        std::ptr::null_mut()
    } else {
        msg_send![bundle, objectForInfoDictionaryKey: key]
    };
    if description.is_null() {
        finish(Err(
            "This build cannot ask for your location. Open the installed Flowlist app and try again."
                .to_string(),
        ));
        return true;
    }

    let existing = MANAGER.lock().map(|value| *value).unwrap_or(0);
    if existing != 0 {
        let manager = existing as *mut Object;
        let status: i64 = msg_send![manager, authorizationStatus];
        if status == 1 || status == 2 {
            finish(Err(
                "Location access was denied. Enable Flowlist in System Settings → Privacy & Security → Location Services."
                    .to_string(),
            ));
            return true;
        }
        let _: () = msg_send![manager, startUpdatingLocation];
        return true;
    }

    let Some(protocol) = Protocol::get("CLLocationManagerDelegate") else {
        return false;
    };
    if let Some(mut declaration) = ClassDecl::new("FlowlistLocationDelegate", class!(NSObject)) {
        declaration.add_protocol(protocol);
        unsafe {
            declaration.add_method(
                sel!(locationManager:didUpdateLocations:),
                did_update as extern "C" fn(&Object, Sel, *mut Object, *mut Object),
            );
            declaration.add_method(
                sel!(locationManager:didFailWithError:),
                did_fail as extern "C" fn(&Object, Sel, *mut Object, *mut Object),
            );
            declaration.add_method(
                sel!(locationManagerDidChangeAuthorization:),
                authorization_changed as extern "C" fn(&Object, Sel, *mut Object),
            );
            declaration.add_method(
                sel!(locationManager:didChangeAuthorizationStatus:),
                legacy_authorization as extern "C" fn(&Object, Sel, *mut Object, i64),
            );
        }
        declaration.register();
    }

    let manager: *mut Object = msg_send![class!(CLLocationManager), new];
    if manager.is_null() {
        return false;
    }
    let delegate: *mut Object = msg_send![class!(FlowlistLocationDelegate), new];
    if delegate.is_null() {
        return false;
    }
    let _: () = msg_send![manager, setDelegate: delegate];
    // kCLLocationAccuracyHundredMeters.
    let _: () = msg_send![manager, setDesiredAccuracy: 100.0f64];
    let when: Sel = sel!(requestWhenInUseAuthorization);
    if msg_send![manager, respondsToSelector: when] {
        let _: () = msg_send![manager, requestWhenInUseAuthorization];
    } else {
        let _: () = msg_send![manager, requestAlwaysAuthorization];
    }
    let status: i64 = msg_send![manager, authorizationStatus];
    if status == 3 || status == 4 {
        let _: () = msg_send![manager, startUpdatingLocation];
    } else if status == 1 || status == 2 {
        finish(Err(
            "Location access was denied. Enable Flowlist in System Settings → Privacy & Security → Location Services."
                .to_string(),
        ));
    }
    // The manager's delegate is weak; keep both alive for the process.
    let _: () = msg_send![manager, retain];
    let _: () = msg_send![delegate, retain];
    if let Ok(mut value) = MANAGER.lock() {
        *value = manager as usize;
    }
    if let Ok(mut value) = DELEGATE.lock() {
        *value = delegate as usize;
    }
    true
}


#[cfg(test)]
mod tests {
    /// Outside an app bundle there is no usage description. The request must
    /// fail with a message instead of letting TCC kill the process.
    #[test]
    fn a_bare_binary_refuses_instead_of_crashing() {
        let receiver = super::request().expect("a receiver");
        let result = futures::executor::block_on(receiver).expect("a reply");
        assert!(result.is_err(), "a bare binary has no location permission");
    }
}
