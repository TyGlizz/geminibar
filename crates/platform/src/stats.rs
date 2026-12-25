//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// The graphics card, when it is asked for and is an NVIDIA one.
    pub gpu: Option<Gpu>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gpu {
    pub name: String,
    /// 0–1.
    pub load: f32,
    /// Degrees Celsius.
    pub temp: u32,
    pub mem_used: u64,
    pub mem_total: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    per_process: std::collections::HashMap<u32, u64>,
    process_total: u64,
    /// Loaded the first time the card is asked for; `Some(None)` when there is none to read.
    nvml: Option<Option<Nvml>>,
}

/// NVIDIA's own counters, read straight from the driver. Each look is a few microseconds and
/// asks the card for nothing it does not already keep, so games do not notice.
struct Nvml {
    dev: *mut std::ffi::c_void,
    name: String,
    util: unsafe extern "system" fn(*mut std::ffi::c_void, *mut [u32; 2]) -> i32,
    temp: unsafe extern "system" fn(*mut std::ffi::c_void, u32, *mut u32) -> i32,
    mem: unsafe extern "system" fn(*mut std::ffi::c_void, *mut [u64; 3]) -> i32,
}
// The handle is only a number the driver hands out; the sampler lives on one thread anyway.
unsafe impl Send for Nvml {}

impl Nvml {
    fn load() -> Option<Nvml> {
        use windows::Win32::System::LibraryLoader::*;
        unsafe {
            // Only from System32, where the driver puts it, so no other copy can be slipped in.
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let f = |n: PCSTR| GetProcAddress(lib, n);
            let init: unsafe extern "system" fn() -> i32 = std::mem::transmute(f(s!("nvmlInit_v2"))?);
            let handle: unsafe extern "system" fn(u32, *mut *mut std::ffi::c_void) -> i32 = std::mem::transmute(f(s!("nvmlDeviceGetHandleByIndex_v2"))?);
            let name: unsafe extern "system" fn(*mut std::ffi::c_void, *mut u8, u32) -> i32 = std::mem::transmute(f(s!("nvmlDeviceGetName"))?);
            let n = Nvml {
                dev: std::ptr::null_mut(),
                name: String::new(),
                util: std::mem::transmute(f(s!("nvmlDeviceGetUtilizationRates"))?),
                temp: std::mem::transmute(f(s!("nvmlDeviceGetTemperature"))?),
                mem: std::mem::transmute(f(s!("nvmlDeviceGetMemoryInfo"))?),
            };
            if init() != 0 {
                return None;
            }
            let mut dev = std::ptr::null_mut();
            if handle(0, &mut dev) != 0 {
                return None;
            }
            let mut buf = [0u8; 96];
            let label = if name(dev, buf.as_mut_ptr(), buf.len() as u32) == 0 {
                let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
                String::from_utf8_lossy(&buf[..end]).trim_start_matches("NVIDIA ").to_string()
            } else {
                "GPU".into()
            };
            Some(Nvml { dev, name: label, ..n })
        }
    }
    fn read(&self) -> Option<Gpu> {
        let (mut u, mut t, mut m) = ([0u32; 2], 0u32, [0u64; 3]);
        unsafe {
            if (self.util)(self.dev, &mut u) != 0 {
                return None;
            }
            let _ = (self.temp)(self.dev, 0, &mut t);
            let _ = (self.mem)(self.dev, &mut m);
        }
        Some(Gpu { name: self.name.clone(), load: u[0].min(100) as f32 / 100.0, temp: t, mem_used: m[2], mem_total: m[0] })
    }
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    /// `gpu`: also look at the graphics card. Nothing of it is loaded until then.
    pub fn sample(&mut self, gpu: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let gpu = if gpu { self.nvml.get_or_insert_with(Nvml::load).as_ref().and_then(Nvml::read) } else { None };
        Stats { gpu, cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: disks(), down, up }
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let mut out: Vec<Process> = vec![];
        let mut seen = std::collections::HashMap::new();
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let (mut buf, mut len) = ([0u16; 1024], 1024u32);
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let used = ft(k) + ft(u);
                    let cpu = self.per_process.get(&pid).map_or(0.0, |old| used.saturating_sub(*old) as f32 / dt as f32);
                    seen.insert(pid, used);
                    if !exe.is_empty() {
                        match out.iter_mut().find(|o| o.exe == exe) {
                            Some(o) => {
                                o.cpu += cpu;
                                o.memory += c.PrivateUsage as u64;
                            }
                            None => out.push(Process { exe, cpu, memory: c.PrivateUsage as u64 }),
                        }
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

pub fn disks() -> Vec<Disk> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| unsafe {
            let letter = (b'A' + i as u8) as char;
            let root = HSTRING::from(format!("{letter}:\\"));
            if GetDriveTypeW(&root) != FIXED {
                return None;
            }
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total })
        })
        .collect()
}
