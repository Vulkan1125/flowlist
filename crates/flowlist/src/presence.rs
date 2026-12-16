//! User-presence confirmation before reading a saved quick-unlock key, plus
//! automatic vault locking when the screen locks or the display sleeps.
//!
//! macOS asks LocalAuthentication for Touch ID or Apple Watch confirmation.
//! Windows asks Windows Hello through `UserConsentVerifier`. Other platforms
//! keep their existing credential-store quick unlock without a biometric gate.
//! The passphrase and recovery key remain available everywhere.

/// Name of the platform biometric confirmation, or empty when the platform
/// has no biometric prompt wired up.
pub(crate) fn biometric_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Touch ID or Apple Watch"
    }
    #[cfg(target_os = "windows")]
    {
        "Windows Hello"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        ""
    }
}

/// Ask the platform to confirm the user is present before the saved vault
/// key is read from the credential store. Call this off the UI thread.
pub(crate) fn authenticate_user_presence(reason: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        platform::authenticate(reason)
    }
    #[cfg(target_os = "windows")]
    {
        platform::authenticate(reason)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = reason;
        Ok(())
    }
}

/// Start listening for screen-lock and display-sleep events. Safe to call
/// more than once; only the first call installs the platform observers.
pub(crate) fn install_screen_lock_observer() {
    #[cfg(target_os = "macos")]
    {
        platform::install_screen_lock_observer();
    }
}

/// True when the screen locked or the display slept since the last check, or
/// is locked/asleep right now. Consumes a queued event so one sleep triggers
/// one automatic lock.
pub(crate) fn screen_lock_detected() -> bool {
    #[cfg(target_os = "macos")]
    {
        platform::screen_lock_detected()
    }
    #[cfg(target_os = "windows")]
    {
        platform::screen_is_locked()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::c_void;
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use block::ConcreteBlock;
    use objc::runtime::{BOOL, NO, Object};
    use objc::{class, msg_send, sel, sel_impl};

    #[link(name = "LocalAuthentication", kind = "framework")]
    unsafe extern "C" {}

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayIsAsleep(display: u32) -> i32;
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: *const c_void);
    }

    /// NSWorkspace sleep and distributed screen-lock callbacks only set this
    /// flag; the GUI timer consumes it on the main thread. The flag survives
    /// sleep, so a lock during display sleep is applied as soon as the timer
    /// runs again.
    static SCREEN_LOCK_EVENT: AtomicBool = AtomicBool::new(false);
    static OBSERVERS: Once = Once::new();

    #[repr(C)]
    struct OperatingSystemVersion {
        major: i64,
        minor: i64,
        patch: i64,
    }

    struct AutoreleasePool(*mut Object);

    impl AutoreleasePool {
        fn new() -> Self {
            unsafe {
                let pool: *mut Object = msg_send![class!(NSAutoreleasePool), new];
                Self(pool)
            }
        }
    }

    impl Drop for AutoreleasePool {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _: () = msg_send![self.0, drain];
                }
            }
        }
    }

    fn ns_string(text: &str) -> *mut Object {
        let text = std::ffi::CString::new(text).unwrap_or_default();
        unsafe {
            msg_send![
                class!(NSString),
                stringWithUTF8String: text.as_ptr()
            ]
        }
    }

    /// LAPolicyDeviceOwnerAuthenticationWithBiometricsOrCompanion (macOS 15+)
    /// accepts Touch ID and Apple Watch. Older macOS only offers Touch ID.
    fn biometric_policy() -> i64 {
        unsafe {
            let info: *mut Object = msg_send![class!(NSProcessInfo), processInfo];
            let at_least_15: BOOL = msg_send![
                info,
                isOperatingSystemAtLeastVersion: OperatingSystemVersion {
                    major: 15,
                    minor: 0,
                    patch: 0,
                }
            ];
            if at_least_15 != NO { 4 } else { 1 }
        }
    }

    fn la_error_message(error: *mut Object) -> String {
        let code: i64 = if error.is_null() {
            0
        } else {
            unsafe { msg_send![error, code] }
        };
        match code {
            -2 | -3 | -4 => {
                "Authentication was cancelled. Enter your passphrase to unlock.".to_string()
            }
            -1 | -5 | -10 => {
                "Couldn’t verify you. Enter your passphrase to unlock.".to_string()
            }
            -6 | -7 | -11 | -12 | -13 => {
                "Touch ID or Apple Watch isn’t available. Enter your passphrase to unlock."
                    .to_string()
            }
            -8 => {
                "Touch ID is locked. Unlock it in System Settings or enter your passphrase."
                    .to_string()
            }
            _ => "Authentication didn’t complete. Enter your passphrase to unlock.".to_string(),
        }
    }

    pub(super) fn authenticate(reason: &str) -> Result<(), String> {
        let _pool = AutoreleasePool::new();
        unsafe {
            let context: *mut Object = msg_send![class!(LAContext), new];
            if context.is_null() {
                return Err(
                    "Could not start Touch ID. Enter your passphrase to unlock.".to_string(),
                );
            }
            let policy = biometric_policy();
            let mut error: *mut Object = std::ptr::null_mut();
            let can: BOOL = msg_send![context, canEvaluatePolicy: policy error: &mut error];
            if can == NO {
                let message = la_error_message(error);
                let _: () = msg_send![context, release];
                return Err(message);
            }
            // Hide the system password fallback; the library passphrase field
            // in the sheet is the fallback Flowlist can actually verify.
            let empty = ns_string("");
            let _: () = msg_send![context, setLocalizedFallbackTitle: empty];
            let cancel = ns_string("Use Passphrase");
            let _: () = msg_send![context, setLocalizedCancelTitle: cancel];

            let (sender, receiver) = mpsc::channel();
            let reply = ConcreteBlock::new(move |success: BOOL, error: *mut Object| {
                let outcome = if success != NO {
                    Ok(())
                } else {
                    Err(la_error_message(error))
                };
                let _ = sender.send(outcome);
            });
            let reply = reply.copy();
            let reason = ns_string(reason);
            let _: () = msg_send![
                context,
                evaluatePolicy: policy
                localizedReason: reason
                reply: reply
            ];
            let outcome = receiver
                .recv_timeout(Duration::from_secs(180))
                .unwrap_or_else(|_| {
                    Err("Authentication timed out. Enter your passphrase to unlock.".to_string())
                });
            let _: () = msg_send![context, release];
            outcome
        }
    }

    pub(super) fn install_screen_lock_observer() {
        OBSERVERS.call_once(|| unsafe {
            let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
            let center: *mut Object = msg_send![class!(NSNotificationCenter), defaultCenter];
            let distributed: *mut Object =
                msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let block = ConcreteBlock::new(|_note: *mut Object| {
                SCREEN_LOCK_EVENT.store(true, Ordering::SeqCst);
            });
            let block = block.copy();
            let queue: *mut Object = std::ptr::null_mut();
            for name in [
                "NSWorkspaceScreensDidSleepNotification",
                "NSWorkspaceWillSleepNotification",
            ] {
                let name = ns_string(name);
                let _: *mut Object = msg_send![
                    center,
                    addObserverForName: name
                    object: workspace
                    queue: queue
                    usingBlock: block.clone()
                ];
            }
            let name = ns_string("com.apple.screenIsLocked");
            let _: *mut Object = msg_send![
                distributed,
                addObserverForName: name
                object: std::ptr::null_mut::<Object>()
                queue: queue
                usingBlock: block
            ];
        });
    }

    fn screen_is_locked() -> bool {
        let _pool = AutoreleasePool::new();
        unsafe {
            if CGDisplayIsAsleep(CGMainDisplayID()) != 0 {
                return true;
            }
            let dictionary = CGSessionCopyCurrentDictionary();
            if dictionary.is_null() {
                return false;
            }
            let key = ns_string("CGSSessionScreenIsLocked");
            let value: *mut Object = msg_send![
                dictionary as *mut Object,
                objectForKey: key
            ];
            let locked = if value.is_null() {
                false
            } else {
                let value: BOOL = msg_send![value, boolValue];
                value != NO
            };
            CFRelease(dictionary);
            locked
        }
    }

    pub(super) fn screen_lock_detected() -> bool {
        let event = SCREEN_LOCK_EVENT.swap(false, Ordering::SeqCst);
        event || screen_is_locked()
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory,
        WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
    };
    use windows::core::{HSTRING, PWSTR};

    pub(super) fn authenticate(reason: &str) -> Result<(), String> {
        let message = HSTRING::from(reason);
        let operation = UserConsentVerifier::RequestVerificationAsync(&message)
            .map_err(|_| "Windows Hello isn’t available. Enter your passphrase to unlock.".to_string())?;
        let result = operation
            .get()
            .map_err(|_| "Windows Hello didn’t complete. Enter your passphrase to unlock.".to_string())?;
        if result == UserConsentVerificationResult::Verified {
            return Ok(());
        }
        if result == UserConsentVerificationResult::Canceled {
            return Err("Authentication was cancelled. Enter your passphrase to unlock.".to_string());
        }
        if result == UserConsentVerificationResult::DisabledByPolicy {
            return Err(
                "Windows Hello is disabled by policy. Enter your passphrase to unlock.".to_string(),
            );
        }
        if result == UserConsentVerificationResult::DeviceBusy {
            return Err(
                "Windows Hello is busy. Try again or enter your passphrase to unlock.".to_string(),
            );
        }
        if result == UserConsentVerificationResult::RetriesExhausted {
            return Err(
                "Windows Hello couldn’t verify you. Enter your passphrase to unlock.".to_string(),
            );
        }
        Err("Windows Hello isn’t set up on this device. Enter your passphrase to unlock."
            .to_string())
    }

    pub(super) fn screen_is_locked() -> bool {
        unsafe {
            let mut buffer = PWSTR::null();
            let mut bytes = 0u32;
            if WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                WTS_CURRENT_SESSION,
                WTSSessionInfoEx,
                &mut buffer,
                &mut bytes,
            )
            .is_err()
            {
                return false;
            }
            let locked = if !buffer.is_null()
                && bytes as usize >= std::mem::size_of::<WTSINFOEXW>()
            {
                let info = &*(buffer.0 as *const WTSINFOEXW);
                info.Level == 1
                    && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
            } else {
                false
            };
            if !buffer.is_null() {
                WTSFreeMemory(buffer.0 as *mut std::ffi::c_void);
            }
            locked
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_platforms_name_their_biometric_prompt() {
        if cfg!(any(target_os = "macos", target_os = "windows")) {
            assert!(!biometric_label().is_empty());
        } else {
            assert!(biometric_label().is_empty());
        }
    }
}
