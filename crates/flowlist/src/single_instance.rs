//! Hand a second Windows launch to the running GUI.
//!
//! Clicking a toast starts the executable again. The first GUI owns a named
//! pipe keyed by the library path; later launches write one command and exit,
//! so a single window keeps editing the library.

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;
    use std::thread;

    use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
    use windows::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_SHARE_NONE,
        FlushFileBuffers, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
    };
    use windows::core::HSTRING;

    /// A request from a later launch.
    pub enum Command {
        Show,
        OpenTask(String),
        OpenEmail(String),
    }

    pub struct Instance {
        pub receiver: UnboundedReceiver<Command>,
    }

    /// `Ok(Some(_))` when this process owns the library, `Ok(None)` when the
    /// request was handed to an existing instance and this process should exit.
    pub fn claim(
        key: &str,
        open_task: Option<&str>,
        open_email: Option<&str>,
    ) -> std::io::Result<Option<Instance>> {
        let name = HSTRING::from(pipe_name(key));
        let handle = unsafe {
            CreateNamedPipeW(
                &name,
                PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                4096,
                4096,
                0,
                None,
            )
        };
        if handle.is_invalid() {
            let error = unsafe { GetLastError() };
            // ERROR_ACCESS_DENIED means another process created the first
            // instance of this pipe.
            if error.0 == 5 {
                forward(&name, open_task, open_email)?;
                return Ok(None);
            }
            return Err(std::io::Error::other(format!(
                "could not create the single-instance pipe (error {})",
                error.0
            )));
        }

        let (sender, receiver) = unbounded();
        let raw = handle.0 as isize;
        thread::Builder::new()
            .name("flowlist-instance".into())
            .spawn(move || serve(raw, sender))?;
        Ok(Some(Instance { receiver }))
    }

    fn serve(raw: isize, sender: UnboundedSender<Command>) {
        let handle = HANDLE(raw as *mut c_void);
        loop {
            // ERROR_PIPE_CONNECTED is fine; ReadFile below gets the message.
            let _ = unsafe { ConnectNamedPipe(handle, None) };
            let mut buffer = [0u8; 4096];
            let mut read = 0u32;
            if unsafe { ReadFile(handle, Some(&mut buffer), Some(&mut read), None) }.is_ok()
                && read > 0
            {
                let text = String::from_utf8_lossy(&buffer[..read as usize]);
                if let Some(command) = parse(text.trim())
                    && sender.unbounded_send(command).is_err()
                {
                    break;
                }
            }
            let _ = unsafe { DisconnectNamedPipe(handle) };
        }
        let _ = unsafe { CloseHandle(handle) };
    }

    fn forward(
        name: &HSTRING,
        open_task: Option<&str>,
        open_email: Option<&str>,
    ) -> std::io::Result<()> {
        let message = if let Some(id) = open_task {
            format!("open-task {id}\n")
        } else if let Some(path) = open_email {
            format!("open-email {path}\n")
        } else {
            "show\n".to_string()
        };
        let mut attempt = 0;
        loop {
            match unsafe {
                CreateFileW(
                    name,
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            } {
                Ok(handle) => {
                    let mut written = 0u32;
                    let result = unsafe {
                        WriteFile(handle, Some(message.as_bytes()), Some(&mut written), None)
                    };
                    let _ = unsafe { FlushFileBuffers(handle) };
                    let _ = unsafe { CloseHandle(handle) };
                    return result.map_err(|error| {
                        std::io::Error::other(format!(
                            "could not pass the request to Flowlist: {error}"
                        ))
                    });
                }
                // ERROR_PIPE_BUSY: the owner is between connections.
                Err(error) if error.code().0 as u32 == 0x8007_00E7 && attempt < 20 => {
                    attempt += 1;
                    unsafe {
                        let _ = WaitNamedPipeW(name, 100);
                    }
                }
                Err(error) => {
                    return Err(std::io::Error::other(format!(
                        "could not reach the running Flowlist: {error}"
                    )));
                }
            }
        }
    }

    pub(super) fn parse(text: &str) -> Option<Command> {
        if text == "show" {
            Some(Command::Show)
        } else if let Some(id) = text.strip_prefix("open-task ").filter(|id| !id.is_empty()) {
            Some(Command::OpenTask(id.to_string()))
        } else {
            text.strip_prefix("open-email ")
                .filter(|path| !path.is_empty())
                .map(|path| Command::OpenEmail(path.to_string()))
        }
    }

    pub(super) fn pipe_name(key: &str) -> String {
        // FNV-1a keeps the name short and stable while separating libraries.
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in key.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!(r"\\.\pipe\dev.flowlist.Flowlist.{hash:016x}")
    }
}

#[cfg(target_os = "windows")]
pub use platform::{Command, Instance, claim};

#[cfg(test)]
mod tests {
    #[cfg(target_os = "windows")]
    use super::platform::{Command, parse, pipe_name};

    #[cfg(target_os = "windows")]
    #[test]
    fn commands_round_trip() {
        assert!(matches!(parse("show"), Some(Command::Show)));
        match parse("open-task 01ABC") {
            Some(Command::OpenTask(id)) => assert_eq!(id, "01ABC"),
            _ => panic!("open-task was not parsed"),
        }
        assert!(parse("open-task ").is_none());
        match parse(r"open-email C:\Mail\A message.eml") {
            Some(Command::OpenEmail(path)) => assert_eq!(path, r"C:\Mail\A message.eml"),
            _ => panic!("open-email was not parsed"),
        }
        assert!(parse("open-email ").is_none());
        assert!(parse("something else").is_none());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn pipe_names_are_scoped_to_the_library() {
        assert_ne!(pipe_name(r"C:\a"), pipe_name(r"C:\b"));
        assert_eq!(pipe_name(r"C:\a"), pipe_name(r"C:\a"));
    }
}
