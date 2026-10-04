//! The system-metrics feed: the wire codes a metric message carries, the worker
//! that samples memory, CPU, and network off the UI thread, and the post that
//! wakes the UI thread with each sample.

// -- Crate Imports --
use super::AppState;
use crate::app::workers::Worker;
use crate::error::Error;
use crate::platform::{
    CpuLoadSampler, NetworkThroughputSampler, WakeupPostError, WorkerMessage, WorkerPoster,
    sample_system_memory_load,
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
    // value stays stable as kinds are added or reordered — the posting worker and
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
    /// Spawn the background workers and hand each to the supervisor. Call after
    /// the windows exist and are shown, so the worker has a live target to wake.
    pub fn spawn_workers(&mut self) -> Result<(), Error> {
        // The system metrics are machine-global, so any live UI-thread window
        // serves as the wakeup target: each message fans out to every bar in
        // `on_worker_message`, not only the one posted to. Post to the first bar
        // (the primary, and the only one today); with no bar there is nothing to
        // update.
        let Some(bar_instance) = self.bars.first() else {
            return Ok(());
        };
        let poster: WorkerPoster = bar_instance.handle.worker_poster();

        // Read the sampling cadence from the config before the samplers move into
        // the worker closure below; a `Duration` is `Copy`, so this leaves no
        // borrow of `self` outstanding across the spawn.
        let sample_interval = self.config.monitoring.sample_interval;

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
            // The network rate is a `u64`; the message payload is a `usize`, so
            // this narrows on a 32-bit target. Hexway builds 64-bit only, where
            // `usize` is 64 bits and the value passes through intact — the receiver
            // widens it back with `payload as u64`.
            post_metric(
                &poster,
                MetricKind::Network,
                network_sampler.sample() as usize,
            );
        };

        let worker = Worker::spawn("system-metrics", sample_interval, sample_and_post)
            .map_err(crate::app::Error::from)?;
        self.workers.add(worker);
        Ok(())
    }
}

/// Post one metric sample to the UI thread under its wire code, logging a lost
/// post rather than failing. A dropped sample is harmless — the window is gone at
/// shutdown, or its queue is momentarily full — and never fatal, so the worker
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
