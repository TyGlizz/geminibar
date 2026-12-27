//! Talking to another program on this computer. Reading and waiting for a command are one wait, so nothing runs in between.
use smooth_core::discord::Frames;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

pub(crate) struct Signal(pub HANDLE);
// An event may be set from any thread.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}
impl Signal {
    pub fn new() -> Result<Signal> {
        unsafe { CreateEventW(None, false, false, None) }.map(Signal)
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Pipe {
    h: HANDLE,
    ready: Signal,
    sent: Signal,
    // Windows writes into these while a read is under way, so they must not move.
    o: Box<OVERLAPPED>,
    buf: Box<[u8; 16384]>,
    reading: bool,
    frames: Frames,
}
pub(crate) enum Got {
    Frame(u32, String),
    Woken,
    /// Nothing at all for as long as was asked.
    Quiet,
}
impl Pipe {
    fn new(h: HANDLE) -> Option<Pipe> {
        let (Ok(ready), Ok(sent)) = (Signal::new(), Signal::new()) else {
            let _ = unsafe { CloseHandle(h) };
            return None;
        };
        Some(Pipe { h, ready, sent, o: Default::default(), buf: Box::new([0; 16384]), reading: false, frames: Frames::default() })
    }
    /// One that somebody else has opened.
    pub fn open(name: &str) -> Option<Pipe> {
        let how = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
        let h = unsafe { CreateFileW(&HSTRING::from(name), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, how, None) }.ok()?;
        Pipe::new(h)
    }
    /// One of our own, only for this user on this computer. Waits for somebody to come; `None` when woken up before.
    pub fn serve(name: &str, wake: &Signal) -> Result<Option<Pipe>> {
        unsafe {
            let mut only = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:P(A;;GA;;;OW)"), SDDL_REVISION_1, &mut only, None)?;
            let to = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: only.0, bInheritHandle: false.into() };
            // The first of its name, so that nobody else can stand in for us.
            let how = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE;
            let h = CreateNamedPipeW(&HSTRING::from(name), how, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, 1, 16384, 16384, 0, Some(&to));
            let failed = Error::from_thread();
            LocalFree(Some(HLOCAL(only.0)));
            if h.is_invalid() {
                return Err(failed);
            }
            let p = Pipe::new(h).ok_or(E_FAIL)?;
            let mut o = OVERLAPPED { hEvent: p.ready.0, ..Default::default() };
            match ConnectNamedPipe(h, Some(&mut o)) {
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => return Ok(Some(p)),
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e),
                _ => {}
            }
            let came = WaitForMultipleObjects(&[p.ready.0, wake.0], false, INFINITE) == WAIT_OBJECT_0;
            if !came {
                let _ = CancelIoEx(h, Some(&o));
            }
            let mut n = 0;
            let done = GetOverlappedResult(h, &o, &mut n, true);
            if came {
                done.map(|_| Some(p))
            } else {
                Ok(None)
            }
        }
    }
    /// The program at the other end of one of our own.
    pub fn guest(&self) -> Option<std::path::PathBuf> {
        unsafe {
            let mut pid = 0;
            GetNamedPipeClientProcessId(self.h, &mut pid).ok()?;
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let (mut b, mut n) = ([0u16; 1024], 1024);
            let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
            let _ = CloseHandle(p);
            r.ok()?;
            Some(String::from_utf16_lossy(&b[..n as usize]).into())
        }
    }
    pub fn write(&mut self, kind: u32, s: &str) -> Result<()> {
        let b = Frames::pack(kind, s);
        unsafe {
            let mut o = OVERLAPPED { hEvent: self.sent.0, ..Default::default() };
            if let Err(e) = WriteFile(self.h, Some(&b), None, Some(&mut o)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(e);
                }
            }
            // Never leave while Windows may still use `o` and `b`.
            if WaitForSingleObject(self.sent.0, 3000) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h, Some(&o));
            }
            let mut n = 0;
            GetOverlappedResult(self.h, &o, &mut n, true)
        }
    }
    /// The next message, or a command that came in the meantime.
    pub fn next(&mut self, wake: &Signal, ms: u32) -> Result<Got> {
        loop {
            match self.frames.take() {
                Ok(Some((k, s))) => return Ok(Got::Frame(k, s)),
                Ok(None) => {}
                Err(_) => return Err(E_FAIL.into()),
            }
            unsafe {
                if !self.reading {
                    *self.o = OVERLAPPED { hEvent: self.ready.0, ..Default::default() };
                    if let Err(e) = ReadFile(self.h, Some(&mut self.buf[..]), None, Some(&mut *self.o)) {
                        if e.code() != ERROR_IO_PENDING.to_hresult() {
                            return Err(e);
                        }
                    }
                    self.reading = true;
                }
                match WaitForMultipleObjects(&[self.ready.0, wake.0], false, ms) {
                    WAIT_TIMEOUT => return Ok(Got::Quiet),
                    WAIT_OBJECT_0 => {
                        let mut n = 0;
                        self.reading = false;
                        GetOverlappedResult(self.h, &*self.o, &mut n, true)?;
                        if n == 0 {
                            return Err(E_FAIL.into());
                        }
                        self.frames.push(&self.buf[..n as usize]);
                    }
                    WAIT_FAILED => return Err(Error::from_thread()),
                    _ => return Ok(Got::Woken),
                }
            }
        }
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.reading {
                let mut n = 0;
                let _ = CancelIoEx(self.h, Some(&*self.o));
                let _ = GetOverlappedResult(self.h, &*self.o, &mut n, true);
            }
            let _ = CloseHandle(self.h);
        }
    }
}
