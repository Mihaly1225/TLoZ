use std::time::{Duration, Instant};

const LIMIT: usize = 1024 * 1024 * 1024;
const TRIM_AT: usize = LIMIT - 128 * 1024 * 1024;

pub struct Budget {
    next_check: Instant,
    #[cfg(target_os = "windows")]
    _job: Option<windows::Job>,
}

impl Budget {
    pub fn new() -> Self {
        Self {
            next_check: Instant::now(),
            #[cfg(target_os = "windows")]
            _job: windows::Job::attach(LIMIT),
        }
    }

    pub fn should_trim(&mut self, now: Instant) -> bool {
        if now < self.next_check {
            return false;
        }
        self.next_check = now + Duration::from_secs(1);
        crate::telemetry::memory_bytes().is_some_and(|bytes| bytes >= TRIM_AT)
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use std::{ffi::c_void, mem::size_of, ptr};

    type Handle = *mut c_void;
    const EXTENDED_LIMITS: i32 = 9;
    const PROCESS_MEMORY: u32 = 0x100;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        process_time: i64,
        job_time: i64,
        flags: u32,
        min_working_set: usize,
        max_working_set: usize,
        active_processes: u32,
        affinity: usize,
        priority: u32,
        scheduling: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io_counters: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, size: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn GetCurrentProcess() -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
    }

    pub struct Job(Handle);

    impl Job {
        pub fn attach(bytes: usize) -> Option<Self> {
            let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if handle.is_null() {
                return None;
            }
            let job = Self(handle);
            let limits = ExtendedLimits {
                basic: BasicLimits {
                    flags: PROCESS_MEMORY,
                    ..Default::default()
                },
                process_memory: bytes,
                ..Default::default()
            };
            let assigned = unsafe {
                SetInformationJobObject(
                    job.0,
                    EXTENDED_LIMITS,
                    (&limits as *const ExtendedLimits).cast(),
                    size_of::<ExtendedLimits>() as u32,
                ) != 0
                    && AssignProcessToJobObject(job.0, GetCurrentProcess()) != 0
            };
            if assigned {
                Some(job)
            } else {
                eprintln!("Windows no pudo aplicar el límite de memoria del proceso.");
                None
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }
}
