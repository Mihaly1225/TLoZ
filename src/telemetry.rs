use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
pub use platform::memory_bytes;

#[cfg(not(target_os = "windows"))]
pub fn memory_bytes() -> Option<usize> {
    platform::process().0
}

#[derive(Default)]
pub struct Telemetry {
    pub fps: f32,
    pub ram: Option<f64>,
    pub vram: Option<f64>,
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    updated: Option<Instant>,
    cpu_seconds: Option<f64>,
    platform: platform::Monitor,
}

impl Telemetry {
    pub fn observe(&mut self, frame_time: f32) {
        if frame_time > 0.00001 {
            let fps = frame_time.recip();
            self.fps = if self.fps <= 0.0 {
                fps
            } else {
                self.fps + (fps - self.fps) * 0.12
            };
        }
        let now = Instant::now();
        let elapsed = self.updated.map(|previous| now.duration_since(previous));
        if elapsed.is_some_and(|dt| dt < Duration::from_millis(850)) {
            return;
        }
        self.updated = Some(now);
        let (ram, seconds) = platform::process();
        self.ram = ram.map(|bytes| bytes as f64 / 1_048_576.0);
        let cores = std::thread::available_parallelism().map_or(1.0, |cores| cores.get() as f64);
        self.cpu = self
            .cpu_seconds
            .zip(seconds)
            .zip(elapsed)
            .map(|((old, new), dt)| {
                (100.0 * (new - old) / (dt.as_secs_f64() * cores)).clamp(0.0, 100.0)
            });
        self.cpu_seconds = seconds;
        let (vram, gpu) = self.platform.read(elapsed);
        self.vram = vram.map(|bytes| bytes / 1_048_576.0);
        self.gpu = gpu;
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::time::Duration;

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn ticks(self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    #[repr(C)]
    struct MemoryCounters {
        size: u32,
        faults: u32,
        peak_working: usize,
        working: usize,
        paged_peak: usize,
        paged: usize,
        nonpaged_peak: usize,
        nonpaged: usize,
        pagefile: usize,
        pagefile_peak: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn GetProcessTimes(
            process: Handle,
            created: *mut FileTime,
            exited: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }

    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(process: Handle, info: *mut MemoryCounters, size: u32) -> i32;
    }

    pub fn memory_bytes() -> Option<usize> {
        memory().map(|counters| counters.working.max(counters.pagefile))
    }

    fn memory() -> Option<MemoryCounters> {
        let length = size_of::<MemoryCounters>() as u32;
        let mut info: MemoryCounters = unsafe { zeroed() };
        info.size = length;
        let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut info, length) != 0 };
        ok.then_some(info)
    }

    pub fn process() -> (Option<usize>, Option<f64>) {
        unsafe {
            let process = GetCurrentProcess();
            let ram = memory().map(|counters| counters.working);
            let [mut created, mut exited, mut kernel, mut user] =
                std::array::from_fn(|_| FileTime::default());
            let time =
                (GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) != 0)
                    .then(|| (kernel.ticks() + user.ticks()) as f64 * 0.000_000_1);
            (ram, time)
        }
    }

    #[repr(C)]
    struct Value {
        name: *const u16,
        status: u32,
        number: f64,
    }

    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut Handle) -> i32;
        fn PdhAddEnglishCounterW(
            query: Handle,
            name: *const u16,
            user: usize,
            counter: *mut Handle,
        ) -> i32;
        fn PdhCollectQueryData(query: Handle) -> i32;
        fn PdhGetFormattedCounterArrayW(
            counter: Handle,
            kind: u32,
            bytes: *mut u32,
            count: *mut u32,
            data: *mut Value,
        ) -> i32;
        fn PdhCloseQuery(query: Handle) -> i32;
    }

    #[derive(Default)]
    pub struct Monitor {
        attempted: bool,
        query: Handle,
        memory: Handle,
        engines: Handle,
    }

    impl Monitor {
        fn init(&mut self) {
            self.attempted = true;
            if unsafe { PdhOpenQueryW(null(), 0, &mut self.query) } != 0 {
                return;
            }
            for (name, handle) in [
                (r"\GPU Process Memory(*)\Dedicated Usage", &mut self.memory),
                (r"\GPU Engine(*)\Utilization Percentage", &mut self.engines),
            ] {
                let name: Vec<_> = name.encode_utf16().chain([0]).collect();
                unsafe { PdhAddEnglishCounterW(self.query, name.as_ptr(), 0, handle) };
            }
        }

        pub fn read(&mut self, _: Option<Duration>) -> (Option<f64>, Option<f64>) {
            if !self.attempted {
                self.init();
            }
            if self.query.is_null() || unsafe { PdhCollectQueryData(self.query) } != 0 {
                return (None, None);
            }
            let owner: Vec<u16> = format!("pid_{}_", std::process::id())
                .encode_utf16()
                .collect();
            (
                samples(self.memory, &owner)
                    .into_iter()
                    .reduce(|a, b| a + b),
                samples(self.engines, &owner)
                    .into_iter()
                    .reduce(f64::max)
                    .map(|value| value.clamp(0.0, 100.0)),
            )
        }
    }

    impl Drop for Monitor {
        fn drop(&mut self) {
            if !self.query.is_null() {
                unsafe { PdhCloseQuery(self.query) };
            }
        }
    }

    fn samples(counter: Handle, owner: &[u16]) -> Vec<f64> {
        if counter.is_null() {
            return Vec::new();
        }
        const DOUBLE: u32 = 0x200;
        let mut bytes = 0;
        let mut count = 0;
        unsafe {
            PdhGetFormattedCounterArrayW(counter, DOUBLE, &mut bytes, &mut count, null_mut())
        };
        if bytes == 0 || bytes > 16 * 1_048_576 {
            return Vec::new();
        }
        // The array includes native values followed by aligned UTF-16 names.
        let mut buffer = vec![0_u64; (bytes as usize).div_ceil(size_of::<u64>())];
        let values = buffer.as_mut_ptr().cast::<Value>();
        if unsafe { PdhGetFormattedCounterArrayW(counter, DOUBLE, &mut bytes, &mut count, values) }
            != 0
            || count as usize > buffer.len() * size_of::<u64>() / size_of::<Value>()
        {
            return Vec::new();
        }
        let end = buffer.as_ptr() as usize + buffer.len() * size_of::<u64>();
        unsafe { std::slice::from_raw_parts(values, count as usize) }
            .iter()
            .filter_map(|value| {
                let name = value.name as usize;
                let valid = (value.status == 0 || value.status == 1)
                    && value.number.is_finite()
                    && name >= buffer.as_ptr() as usize
                    && name % size_of::<u16>() == 0
                    && name.saturating_add(std::mem::size_of_val(owner)) <= end;
                if !valid {
                    return None;
                }
                let prefix = unsafe { std::slice::from_raw_parts(value.name, owner.len()) };
                (prefix == owner).then_some(value.number)
            })
            .collect()
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod platform {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::time::Duration;

    #[repr(C)]
    struct TimeSpec {
        seconds: std::ffi::c_long,
        nanos: std::ffi::c_long,
    }

    extern "C" {
        fn clock_gettime(which: i32, time: *mut TimeSpec) -> i32;
    }

    pub fn process() -> (Option<usize>, Option<f64>) {
        let ram = fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("VmRSS:"))
                    .and_then(|line| line.split_ascii_whitespace().next()?.parse::<usize>().ok())
                    .map(|kb| kb * 1024)
            });
        let mut time = TimeSpec {
            seconds: 0,
            nanos: 0,
        };
        let cpu = (unsafe { clock_gettime(2, &mut time) } == 0)
            .then(|| time.seconds as f64 + time.nanos as f64 / 1e9);
        (ram, cpu)
    }

    #[derive(Default)]
    pub struct Monitor {
        engines: BTreeMap<(String, String, String), u64>,
    }

    impl Monitor {
        pub fn read(&mut self, elapsed: Option<Duration>) -> (Option<f64>, Option<f64>) {
            let mut clients = BTreeSet::new();
            let mut engines = BTreeMap::new();
            let mut vram = None;
            for entry in fs::read_dir("/proc/self/fdinfo")
                .into_iter()
                .flatten()
                .flatten()
            {
                let Ok(info) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let value = |key: &str| {
                    info.lines()
                        .find_map(|line| line.strip_prefix(key))
                        .map(str::trim)
                };
                let Some(client) = value("drm-client-id:") else {
                    continue;
                };
                let device = value("drm-pdev:")
                    .or_else(|| value("drm-driver:"))
                    .unwrap_or("drm");
                if !clients.insert((device.to_owned(), client.to_owned())) {
                    continue;
                }
                if let Some(bytes) = value("drm-resident-vram:")
                    .or_else(|| value("drm-memory-vram:"))
                    .and_then(|line| {
                        let mut fields = line.split_ascii_whitespace();
                        let amount: f64 = fields.next()?.parse().ok()?;
                        Some(
                            amount
                                * match fields.next() {
                                    Some("KiB") => 1024.0,
                                    Some("MiB") => 1_048_576.0,
                                    _ => 1.0,
                                },
                        )
                    })
                {
                    vram = Some(vram.unwrap_or(0.0) + bytes);
                }
                for (engine, value) in info.lines().filter_map(|line| line.split_once(':')) {
                    if let Some(engine) = engine.strip_prefix("drm-engine-") {
                        if let Some(ns) = value
                            .split_ascii_whitespace()
                            .next()
                            .and_then(|word| word.parse::<u64>().ok())
                        {
                            engines.insert(
                                (device.to_owned(), client.to_owned(), engine.to_owned()),
                                ns,
                            );
                        }
                    }
                }
            }
            let mut busiest = BTreeMap::<(&str, &str), u64>::new();
            for (key, &ns) in &engines {
                if let Some(&prior) = self.engines.get(key) {
                    *busiest.entry((&key.0, &key.2)).or_default() += ns.saturating_sub(prior);
                }
            }
            let gpu = elapsed.zip(busiest.into_values().max()).map(|(time, ns)| {
                (100.0 * ns as f64 / (time.as_secs_f64() * 1e9)).clamp(0.0, 100.0)
            });
            self.engines = engines;
            (vram, gpu)
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
mod platform {
    #[derive(Default)]
    pub struct Monitor;
    pub fn process() -> (Option<usize>, Option<f64>) {
        (None, None)
    }
    impl Monitor {
        pub fn read(&mut self, _: Option<std::time::Duration>) -> (Option<f64>, Option<f64>) {
            (None, None)
        }
    }
}
