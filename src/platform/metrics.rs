//! The system-metric accessors the background worker samples: memory load as a
//! stateless reading, CPU load and network throughput as stateful samplers that
//! hold the prior reading and report the change since it. Every `windows`/`unsafe`
//! call stays here; the worker above the boundary sees only plain integer
//! values, exactly as `app` sees `LocalTime`.
//!
//! Each sampler holds only integers and a `std::time::Instant` (never a raw OS
//! handle or table pointer across calls), so it is `Send` and moves into the
//! worker thread cleanly, and a table the OS allocates for one sample is freed
//! before that sample returns.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{FILETIME, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

// ###############
// # Memory load #
// ###############

/// The system-wide memory load as a percentage in `0..=100`, the figure Task
/// Manager labels "In use". `std` has no memory-pressure API, so the platform
/// boundary provides this for a background worker to sample while staying
/// windows-rs-free, just as `app` reads `current_local_time`. Stateless: a
/// single reading is already the answer, unlike the CPU and network counters
/// below, which only mean something as a delta between two readings.
pub fn sample_system_memory_load() -> u8 {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` is a correctly sized MEMORYSTATUSEX with `dwLength` set;
    // GlobalMemoryStatusEx fills it in place from this thread's request.
    let query = unsafe { GlobalMemoryStatusEx(&mut status) };
    // The call can only fail on a malformed request, which the fixed `dwLength`
    // above rules out. On the impossible failure, report no load rather than
    // propagate an error a caller cannot act on: a lost sample is harmless, and
    // `dwMemoryLoad` is documented in `0..=100`, so the narrowing never truncates.
    if query.is_ok() {
        status.dwMemoryLoad as u8
    } else {
        0
    }
}

// ############
// # CPU load #
// ############

/// Samples system-wide CPU load as a busy percentage in `0..=100`. `GetSystemTimes`
/// reports monotonic since-boot counters, so a single reading tells us nothing;
/// the sampler keeps the previous reading and reports how much of the interval
/// since it was spent doing work rather than idling. The stored fields are plain
/// `u64` tick counts, so the sampler is `Send` and carries no OS state across the
/// thread boundary.
pub struct CpuLoadSampler {
    /// The idle-tick counter at the previous reading. `GetSystemTimes` folds
    /// idle time *into* the kernel total, so idle is subtracted from the total to
    /// recover the busy portion; it is not a third slice added on top.
    previous_idle_time: u64,
    /// The kernel-tick counter at the previous reading (idle-inclusive).
    previous_kernel_time: u64,
    /// The user-tick counter at the previous reading.
    previous_user_time: u64,
}

impl CpuLoadSampler {
    /// Take the baseline reading. The first `sample` after this yields the first
    /// real figure (the load over the interval between the two), so a caller
    /// shows a placeholder until then rather than a load measured against boot.
    pub fn new() -> CpuLoadSampler {
        let (idle_time, kernel_time, user_time) = read_system_times().unwrap_or((0, 0, 0));
        CpuLoadSampler {
            previous_idle_time: idle_time,
            previous_kernel_time: kernel_time,
            previous_user_time: user_time,
        }
    }

    /// Read the counters again and return the busy percentage over the interval
    /// since the previous reading, then adopt this reading as the new baseline.
    pub fn sample(&mut self) -> u8 {
        let Some((idle_time, kernel_time, user_time)) = read_system_times() else {
            // A lost reading leaves the baseline untouched, so the next sample
            // simply measures over the longer gap rather than reporting garbage.
            return 0;
        };

        // `saturating_sub` because the counters are monotonic; guarding underflow
        // costs nothing and keeps a freak non-monotonic reading from panicking.
        let idle_delta = idle_time.saturating_sub(self.previous_idle_time);
        let kernel_delta = kernel_time.saturating_sub(self.previous_kernel_time);
        let user_delta = user_time.saturating_sub(self.previous_user_time);

        self.previous_idle_time = idle_time;
        self.previous_kernel_time = kernel_time;
        self.previous_user_time = user_time;

        // Kernel time already includes idle, so the whole interval is kernel plus
        // user; busy is that total minus the part spent idling.
        let total_delta = kernel_delta + user_delta;
        if total_delta == 0 {
            // No ticks elapsed between readings (samples taken too close together
            // for the counter's resolution): report no load rather than divide by
            // zero.
            return 0;
        }
        let busy_delta = total_delta.saturating_sub(idle_delta);

        // `total_delta` bounds `busy_delta`, so the ratio is already within
        // `0..=100`; the clamp is a belt-and-braces guard against a rounding edge.
        let busy_percent = busy_delta * 100 / total_delta;
        busy_percent.min(100) as u8
    }
}

/// Read the idle, kernel, and user tick counters as `u64`s, or `None` if the call
/// fails. Each `FILETIME` is a 64-bit tick count split across two 32-bit halves.
fn read_system_times() -> Option<(u64, u64, u64)> {
    let mut idle_time = FILETIME::default();
    let mut kernel_time = FILETIME::default();
    let mut user_time = FILETIME::default();
    // SAFETY: three valid, correctly typed out-params; GetSystemTimes fills each
    // in place with this machine's since-boot tick counters.
    let query = unsafe {
        GetSystemTimes(
            Some(&mut idle_time),
            Some(&mut kernel_time),
            Some(&mut user_time),
        )
    };
    if query.is_ok() {
        Some((
            filetime_as_ticks(idle_time),
            filetime_as_ticks(kernel_time),
            filetime_as_ticks(user_time),
        ))
    } else {
        None
    }
}

/// Fold a `FILETIME`'s high and low 32-bit halves into the single 64-bit tick
/// count they represent.
fn filetime_as_ticks(filetime: FILETIME) -> u64 {
    ((filetime.dwHighDateTime as u64) << 32) | (filetime.dwLowDateTime as u64)
}

// ######################
// # Network throughput #
// ######################

/// Network throughput in bytes per second, received and sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetworkRate {
    pub received: u64,
    pub sent: u64,
}

/// Samples network throughput in bytes per second across every interface, in
/// each direction. The OS reports monotonic since-boot octet counters, so the
/// sampler keeps the previous totals and the instant they were read, and reports
/// the byte deltas divided by the elapsed seconds. The stored fields are plain
/// `u64`s and an `Instant`, so the sampler is `Send` and holds no OS resource
/// across calls: the table the OS allocates for each reading is freed inside
/// that reading.
pub struct NetworkThroughputSampler {
    /// Summed `InOctets` and `OutOctets` across all interfaces at the previous
    /// reading. 64-bit counters (`GetIfTable2`, not the 32-bit `GetIfTable`) so
    /// the totals do not wrap every 4 GB, often enough at gigabit speeds to
    /// produce a visibly wrong rate.
    previous_octets: InterfaceOctets,
    /// When those previous totals were read, for the elapsed-seconds denominator.
    previous_reading_time: Instant,
}

/// Octet totals across every interface, per direction.
#[derive(Clone, Copy, Default)]
struct InterfaceOctets {
    received: u64,
    sent: u64,
}

impl NetworkThroughputSampler {
    /// Take the baseline reading. As with CPU, the first `sample` after this is
    /// the first real rate: the throughput over the interval between the two.
    pub fn new() -> NetworkThroughputSampler {
        NetworkThroughputSampler {
            previous_octets: read_interface_octets().unwrap_or_default(),
            previous_reading_time: Instant::now(),
        }
    }

    /// Read the octet counters again and return the throughput in bytes per second
    /// over the interval since the previous reading, then adopt this reading as
    /// the new baseline.
    pub fn sample(&mut self) -> NetworkRate {
        let Some(octets) = read_interface_octets() else {
            // A lost reading leaves the baseline untouched, so the next sample
            // averages over the longer gap rather than reporting garbage.
            return NetworkRate::default();
        };
        let now = Instant::now();
        let elapsed_seconds = now.duration_since(self.previous_reading_time).as_secs_f64();

        // Guard a vanishingly short interval (two samples taken back to back):
        // dividing by it would inflate the byte delta into a nonsense rate, and a
        // literal zero would divide to infinity. Keep the baseline so the elapsed
        // time simply accumulates until the next reading.
        if elapsed_seconds < MINIMUM_INTERVAL_SECONDS {
            return NetworkRate::default();
        }

        // `saturating_sub` because the counters are monotonic; an interface going
        // away can shrink a sum, and that must read as zero, never underflow.
        let rate = |current: u64, previous: u64| {
            (current.saturating_sub(previous) as f64 / elapsed_seconds) as u64
        };
        let sampled = NetworkRate {
            received: rate(octets.received, self.previous_octets.received),
            sent: rate(octets.sent, self.previous_octets.sent),
        };
        self.previous_octets = octets;
        self.previous_reading_time = now;
        sampled
    }
}

/// The shortest interval treated as real, in seconds. Below it the elapsed-time
/// denominator is untrustworthy, so the sample is dropped rather than divided by.
const MINIMUM_INTERVAL_SECONDS: f64 = 0.001;

/// Sum `InOctets` and `OutOctets` across every network interface, or `None` if
/// the table query fails. `GetIfTable2` allocates the table; it is freed here before
/// returning so a per-sample allocation never leaks.
fn read_interface_octets() -> Option<InterfaceOctets> {
    let mut table_pointer: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: `GetIfTable2` allocates a `MIB_IF_TABLE2` and writes its address
    // through this out-pointer; on success the pointer is non-null and owns the
    // block until `FreeMibTable`.
    let query = unsafe { GetIfTable2(&mut table_pointer) };
    if query != NO_ERROR || table_pointer.is_null() {
        // A non-success code means no table was allocated, so there is nothing to
        // free and nothing to read; report the reading as lost.
        return None;
    }

    // SAFETY: on success `table_pointer` is a valid `MIB_IF_TABLE2` whose
    // `NumEntries` counts the `MIB_IF_ROW2` rows laid out contiguously from the
    // one-element `Table` array (the classic Win32 header-plus-flexible-array
    // layout), so a slice of that length reads exactly the populated rows.
    let octets = unsafe {
        let table = &*table_pointer;
        let rows = std::slice::from_raw_parts(table.Table.as_ptr(), table.NumEntries as usize);
        rows.iter()
            .fold(InterfaceOctets::default(), |running_total, row| {
                // `wrapping_add` so summing many interface counters can never panic
                // on an (astronomically unlikely) overflow; a lost sample is
                // harmless, an arithmetic panic in a worker is not.
                InterfaceOctets {
                    received: running_total.received.wrapping_add(row.InOctets),
                    sent: running_total.sent.wrapping_add(row.OutOctets),
                }
            })
    };

    // SAFETY: `table_pointer` is exactly the block `GetIfTable2` allocated above
    // and has not been freed; the octet totals were copied out just now, so
    // freeing it here releases the per-sample allocation on the success path.
    unsafe {
        FreeMibTable(table_pointer as *const core::ffi::c_void);
    }

    Some(octets)
}
