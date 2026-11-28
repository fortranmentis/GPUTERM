use crate::ssh::agent_monitor::AgentMetric;
use crate::ssh::gpu_monitor::GpuMetric;
use crate::ssh::os_release::OsRelease;
use crate::ssh::telemetry_history::{gpu_history_key, GpuSample, HistorySample};
use crate::ssh::thermal_monitor::ThermalMetric;
use serde::{Deserialize, Serialize};

pub(super) const DEFAULT_INTERVAL_SECS: u64 = 2;
const DEFAULT_IGNORED_FS_TYPES: &[&str] = &[
    "tmpfs", "devtmpfs", "squashfs", "proc", "sysfs", "cgroup", "cgroup2", "overlay", "devfs",
    "autofs",
];

/// Per-connection static host invariants (hostname, CPU model, physical/logical
/// core counts, static fallback clock) queried once per connection instead of
/// every poll cycle.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct HostStaticInfo {
    pub(crate) hostname: Option<String>,
    pub(crate) cpu_model: Option<String>,
    pub(crate) total_cores: Option<u64>,
    pub(crate) online_cores: Option<u64>,
    pub(crate) fallback_clock_ghz: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemMonitorSettings {
    pub telemetry_interval_secs: u64,
    pub display_mode: String,
    pub disk_ignore_fs_types: Vec<String>,
}

impl Default for SystemMonitorSettings {
    fn default() -> Self {
        Self {
            telemetry_interval_secs: DEFAULT_INTERVAL_SECS,
            display_mode: "gpu-system".to_string(),
            disk_ignore_fs_types: DEFAULT_IGNORED_FS_TYPES
                .iter()
                .map(|item| item.to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuMetric {
    pub(crate) model_name: Option<String>,
    pub(crate) usage_percent: Option<f64>,
    pub(crate) load_avg1: Option<f64>,
    pub(crate) load_avg5: Option<f64>,
    pub(crate) load_avg15: Option<f64>,
    pub(crate) total_cores: Option<u64>,
    pub(crate) online_cores: Option<u64>,
    pub(crate) avg_clock_ghz: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryMetric {
    pub(crate) total_mi_b: Option<u64>,
    pub(crate) used_mi_b: Option<u64>,
    pub(crate) available_mi_b: Option<u64>,
    pub(crate) free_mi_b: Option<u64>,
    pub(crate) usage_percent: Option<f64>,
    pub(crate) swap_total_mi_b: Option<u64>,
    pub(crate) swap_used_mi_b: Option<u64>,
    pub(crate) swap_free_mi_b: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMetric {
    pub(crate) filesystem: String,
    pub(crate) fs_type: Option<String>,
    pub(crate) mount_point: String,
    pub(crate) total_bytes: Option<u64>,
    pub(crate) used_bytes: Option<u64>,
    pub(crate) available_bytes: Option<u64>,
    pub(crate) usage_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteUserSession {
    pub(crate) user: String,
    pub(crate) tty: String,
    pub(crate) login_time: String,
    pub(crate) from: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TelemetryErrors {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) cpu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) memory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) disk: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) gpu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) users: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) agents: Option<String>,
    /// Only ever set when a temperature *command* failed or timed out. A host
    /// with no sensors is not an error — that is `ThermalMetric::unsupported`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) thermal: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTelemetry {
    pub(super) session_id: String,
    pub(super) timestamp: String,
    pub(super) hostname: Option<String>,
    pub(super) cpu: Option<CpuMetric>,
    pub(super) memory: Option<MemoryMetric>,
    pub(super) thermal: Option<ThermalMetric>,
    pub(super) disks: Vec<DiskMetric>,
    pub(super) gpu: Vec<GpuMetric>,
    pub(super) users: Vec<RemoteUserSession>,
    pub(super) agents: Vec<AgentMetric>,
    /// The Linux distribution, read once per connection; None elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) os_release: Option<OsRelease>,
    pub(super) errors: TelemetryErrors,
}

/// One CPU time sample in a monotonically increasing unit. Linux fills it from
/// /proc/stat jiffies; Windows from raw perf counters (idle 100 ns ticks vs.
/// the 100 ns wall clock). Usage is the two-poll delta either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuStatSample {
    pub(crate) idle: u64,
    pub(crate) total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteOs {
    Linux,
    MacOs,
    Windows,
}

#[derive(Debug, Default)]
pub(super) struct UnixBatchedTelemetry {
    pub(super) hostname: Option<String>,
    pub(super) cpu: Option<CpuMetric>,
    pub(super) memory: Option<MemoryMetric>,
    pub(super) disks: Vec<DiskMetric>,
    pub(super) users: Vec<RemoteUserSession>,
}

/// Whether every section failed, which the reconnect loop reads as a dead
/// transport.
///
/// `thermal` is deliberately absent from this predicate, in **both** directions:
///
/// * As `telemetry.thermal.is_none()`: macOS answers "unsupported" from a pure
///   function with no command at all, so `thermal` is `Some` even when the
///   transport is dead. ANDing it in would stop this predicate ever firing on a
///   macOS host, and that session would never reconnect.
/// * As `errors.thermal.is_some()`: on WSL2, containers, most VMs, and most
///   Windows hosts there are no sensors, which is `Ok` with an `unsupported`
///   list and therefore no error. ANDing it in would suppress reconnects on
///   exactly the hosts where a hung transport is most likely.
///
/// Temperature is a nice-to-have that most hosts cannot provide; it must never
/// influence whether the SSH session is considered alive.
pub(super) fn telemetry_all_failed(telemetry: &RemoteTelemetry) -> bool {
    telemetry.hostname.is_none()
        && telemetry.cpu.is_none()
        && telemetry.memory.is_none()
        && telemetry.disks.is_empty()
        && telemetry.gpu.is_empty()
        && telemetry.users.is_empty()
        && telemetry.agents.is_empty()
        && telemetry.errors.cpu.is_some()
        && telemetry.errors.memory.is_some()
        && telemetry.errors.disk.is_some()
        && telemetry.errors.agents.is_some()
}

fn is_ignored_fs(disk: &DiskMetric, ignored_fs: &[String]) -> bool {
    disk.fs_type
        .as_deref()
        .is_some_and(|fs| ignored_fs.iter().any(|ignored| ignored.eq_ignore_ascii_case(fs)))
}

impl RemoteTelemetry {
    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }

    /// What the alert rules read from this reading, or None when the poll
    /// failed entirely.
    pub(crate) fn alert_input(&self, ignored_fs: &[String]) -> Option<crate::alerts::AlertInput> {
        let sample = self.history_sample(ignored_fs)?;
        Some(crate::alerts::AlertInput {
            memory_percent: sample.memory_percent,
            disks: self
                .disks
                .iter()
                .filter(|disk| !is_ignored_fs(disk, ignored_fs))
                .map(|disk| (disk.mount_point.clone(), disk.usage_percent))
                .collect(),
            gpus: sample
                .gpus
                .into_iter()
                .map(|gpu| crate::alerts::GpuAlertInput {
                    vram_percent: match (gpu.vram_used_mi_b, gpu.vram_total_mi_b) {
                        (Some(used), Some(total)) if total > 0 => {
                            Some(used as f64 / total as f64 * 100.0)
                        }
                        _ => None,
                    },
                    key: gpu.key,
                    index: gpu.index,
                    name: gpu.name,
                    temperature_c: gpu.temperature_c,
                    util_percent: gpu.util_percent,
                })
                .collect(),
        })
    }

    /// What the usage history keeps from this reading, or None when the
    /// poll failed entirely (a connection error is a gap, not a zero).
    pub(crate) fn history_sample(&self, ignored_fs: &[String]) -> Option<HistorySample> {
        if telemetry_all_failed(self) {
            return None;
        }
        let memory = self.memory.as_ref();
        let disk_max_percent = self
            .disks
            .iter()
            .filter(|disk| !is_ignored_fs(disk, ignored_fs))
            .filter_map(|disk| disk.usage_percent)
            .fold(None, |max: Option<f64>, value| {
                Some(max.map_or(value, |max| max.max(value)))
            });
        Some(HistorySample {
            cpu_percent: self.cpu.as_ref().and_then(|cpu| cpu.usage_percent),
            memory_percent: memory.and_then(|memory| memory.usage_percent),
            swap_percent: memory.and_then(|memory| {
                match (memory.swap_used_mi_b, memory.swap_total_mi_b) {
                    (Some(used), Some(total)) if total > 0 => {
                        Some(used as f64 / total as f64 * 100.0)
                    }
                    _ => None,
                }
            }),
            disk_max_percent,
            gpus: self
                .gpu
                .iter()
                .map(|gpu| GpuSample {
                    key: gpu_history_key(&gpu.uuid, gpu.index),
                    index: gpu.index,
                    name: gpu.name.clone(),
                    util_percent: gpu.gpu_util_percent,
                    vram_used_mi_b: gpu.memory_used_mi_b,
                    vram_total_mi_b: gpu.memory_total_mi_b,
                    temperature_c: gpu.temperature_c,
                    power_w: gpu.power_draw_w,
                    power_limit_w: gpu.power_limit_w,
                })
                .collect(),
        })
    }
}

pub(crate) fn sanitize_settings(mut settings: SystemMonitorSettings) -> SystemMonitorSettings {
    if !matches!(settings.telemetry_interval_secs, 1 | 2 | 5 | 10) {
        settings.telemetry_interval_secs = DEFAULT_INTERVAL_SECS;
    }
    if !matches!(
        settings.display_mode.as_str(),
        "gpu-only" | "system-only" | "gpu-system"
    ) {
        settings.display_mode = "gpu-system".to_string();
    }
    settings.disk_ignore_fs_types = settings
        .disk_ignore_fs_types
        .into_iter()
        .map(|item| item.trim().to_lowercase())
        .filter(|item| !item.is_empty())
        .collect();
    settings
}
