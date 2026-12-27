//! The system-metrics feed: the wire codes a metric message carries, the worker
//! that samples memory, CPU, and network off the UI thread, and the post that
//! wakes the UI thread with each sample.

// -- Crate Imports --
use super::AppState;
use crate::app::workers::Worker;
use crate::error::Error;
use crate::platform::{
    CpuLoadSampler, NetworkRate, NetworkThroughputSampler, WakeupPostError, WorkerMessage,
    WorkerPoster, sample_system_memory_load, trace_start,
};

// ###############
// # Metric kind #
// ###############

/// The kind of metric a worker message carries. On the wire `WorkerMessage.code`
/// is a raw `u32`; naming the kinds here keeps the routing match reading in
/// intent rather than magic numbers, and pins one code per kind for both the
/// posting worker and the receiving handler.
#[derive(Clone, Copy)]
pub(super) enum MetricKind {
    Cpu,
    MemoryLoad,
    Network,
}

impl MetricKind {
    // Wire codes are assigned explicitly (never derived from enum order) so a
    // value stays stable as kinds are added or reordered. The posting worker and
    // the receiving handler must agree on them regardless of declaration order.
    const MEMORY_LOAD_CODE: u32 = 1;
    const CPU_CODE: u32 = 2;
    const NETWORK_CODE: u32 = 3;

    /// The wire code a worker stamps on a message of this kind.
    fn code(self) -> u32 {
        match self {
            MetricKind::Cpu => Self::CPU_CODE,
            MetricKind::MemoryLoad => Self::MEMORY_LOAD_CODE,
            MetricKind::Network => Self::NETWORK_CODE,
        }
    }

    /// Resolve a raw wire code back to a metric kind, or `None` for an
    /// unrecognized code the handler should ignore.
    pub(super) fn from_code(code: u32) -> Option<MetricKind> {
        match code {
            Self::CPU_CODE => Some(MetricKind::Cpu),
            Self::MEMORY_LOAD_CODE => Some(MetricKind::MemoryLoad),
            Self::NETWORK_CODE => Some(MetricKind::Network),
            _ => None,
        }
    }

    /// A short human name for diagnostics, so a lost post names its metric.
    fn name(self) -> &'static str {
        match self {
            MetricKind::Cpu => "cpu",
            MetricKind::MemoryLoad => "memory-load",
            MetricKind::Network => "network",
        }
    }
}

// ##################
// # Metrics worker #
// ##################

impl AppState {
    /// Spawn the background workers and hand each to the supervisor: the
    /// metrics sampler, the launcher, the imagery and apps workers, the
    /// settings writer, and the settings watch. Each one wakes the host window,
    /// which outlives every worker.
    pub fn spawn_workers(&mut self) -> Result<(), Error> {
        self.spawn_metrics_worker()?;
        self.spawn_launcher()?;
        self.spawn_imagery_worker()?;
        self.read_account_at_startup();
        self.spawn_apps_worker()?;
        self.spawn_window_facts_worker()?;
        self.spawn_jump_lists_worker()?;
        self.spawn_arranger()?;
        self.spawn_settings_workers()?;
        trace_start("workers started", String::new);
        self.start_window_tracking();
        trace_start("windows read", String::new);
        self.follow_status_modules();
        // It keeps what it said through the settings writer started above.
        self.say_shortcuts_taken();
        // Before the update worker looks whether it may ask.
        self.take_updates_answer();
        self.begin_update_work();
        Ok(())
    }

    /// Replace the metrics worker after its interval changed. The old one is
    /// stopped and joined first; a failure is reported and leaves no sampler.
    pub(super) fn respawn_metrics_worker(&mut self) {
        self.workers.metrics = None;
        if let Err(error) = self.spawn_metrics_worker() {
            eprintln!("hexway: the metrics worker could not restart: {error}");
        }
    }

    /// Spawn the system-metrics worker at the settings' sample interval.
    fn spawn_metrics_worker(&mut self) -> Result<(), Error> {
        // The system metrics are machine-global, so the wakeup goes to the host
        // and each message fans out to every bar in `on_worker_message`; the
        // worker never targets a bar, so it runs whether or not one exists.
        let poster: WorkerPoster = self.host.handle().worker_poster();

        // Read the sampling cadence from the settings before the samplers move into
        // the worker closure below; a `Duration` is `Copy`, so this leaves no
        // borrow of `self` outstanding across the spawn.
        let sample_interval = self.settings.effective.monitoring.sample_interval;

        // Baseline the stateful samplers here on the UI thread, before they move
        // into the worker. CPU and network are deltas between successive readings,
        // so the first sample the worker takes is measured against this baseline;
        // memory is stateless and needs none. Each holds only integers/an
        // `Instant`, so it crosses to the worker thread cleanly.
        let mut cpu_sampler = CpuLoadSampler::new();
        let mut network_sampler = NetworkThroughputSampler::new();

        let sample_and_post = move || {
            // The worker body stays windows-rs-free: it samples through the safe
            // platform accessors and wakes the UI thread through the poster only.
            // One tick posts all three metrics, each as its own message under its
            // code; a lost post is logged and the others still go out.
            post_metric(
                &poster,
                MetricKind::MemoryLoad,
                sample_system_memory_load() as usize,
            );
            post_metric(&poster, MetricKind::Cpu, cpu_sampler.sample() as usize);
            post_metric(
                &poster,
                MetricKind::Network,
                pack_network_rate(network_sampler.sample()),
            );
        };

        let worker = Worker::spawn("system-metrics", sample_interval, sample_and_post)
            .map_err(crate::app::Error::from)?;
        self.workers.metrics = Some(worker);
        Ok(())
    }
}

// ################
// # Network rate #
// ################

/// Both network directions in one payload, received in the high half and sent
/// in the low half, each held at the most a half carries (4 GB/s), so one
/// message delivers both and a dropped one loses nothing but a sample. Hexway
/// builds 64-bit only, where `usize` holds both halves.
fn pack_network_rate(rate: NetworkRate) -> usize {
    const _: () = assert!(usize::BITS == 64, "a network payload needs 64-bit usize");
    let half = |bytes_per_second: u64| bytes_per_second.min(u64::from(u32::MAX));
    ((half(rate.received) << 32) | half(rate.sent)) as usize
}

/// The received and sent rates a network payload carries.
pub(super) fn unpack_network_rate(payload: usize) -> (u64, u64) {
    let payload = payload as u64;
    (payload >> 32, payload & u64::from(u32::MAX))
}

/// Post one metric sample to the UI thread under its wire code, logging a lost
/// post rather than failing. A dropped sample is harmless (the window is gone at
/// shutdown, or its queue is momentarily full) and never fatal, so the worker
/// logs it and carries on to the next metric and the next tick.
fn post_metric(poster: &WorkerPoster, kind: MetricKind, payload: usize) {
    let message = WorkerMessage {
        code: kind.code(),
        payload,
    };
    let post_result: Result<(), WakeupPostError> = poster.post(message);
    if let Err(post_error) = post_result {
        eprintln!("hexway: {} sample post failed: {post_error}", kind.name());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{pack_network_rate, unpack_network_rate};
    use crate::platform::NetworkRate;

    #[test]
    fn a_network_payload_carries_both_directions() {
        let rate = NetworkRate {
            received: 12_700,
            sent: 1_100,
        };
        assert_eq!(
            unpack_network_rate(pack_network_rate(rate)),
            (12_700, 1_100)
        );
        let flood = NetworkRate {
            received: u64::MAX,
            sent: 5_000_000_000,
        };
        let ceiling = u64::from(u32::MAX);
        assert_eq!(
            unpack_network_rate(pack_network_rate(flood)),
            (ceiling, ceiling)
        );
    }
}
