use super::exec::{
    run_local_command_for, run_remote_command, run_remote_command_for,
    run_remote_command_with_budget, shell_quote,
};
use super::types::{
    CpuMetric, CpuStatSample, DiskMetric, HostStaticInfo, MemoryMetric, RemoteOs,
    RemoteUserSession, TelemetryErrors, UnixBatchedTelemetry,
};
use crate::ssh::gpu_monitor::{
    amd_smi_metric_command, amd_smi_static_command, append_uncovered_linux_drm,
    parse_amd_smi_metric, parse_amd_smi_static, parse_gpu_probe, parse_intel_gpu_top_stream,
    parse_linux_drm_gpus, parse_nvidia_smi_csv, parse_rocm_smi_json, parse_xpu_discovery,
    parse_xpu_stats, xpu_stats_command, GpuMetric, GpuProbe, GPU_PROBE_COMMAND,
    INTEL_GPU_TOP_COMMAND, LINUX_DRM_GPU_COMMAND, NVIDIA_SMI_QUERY, XPU_DISCOVERY_COMMAND,
};
use crate::ssh::macos_monitor;
use crate::ssh::os_release::{parse_os_release, OsRelease, OS_RELEASE_COMMAND};
use crate::ssh::parse_util::{
    kib_to_mib, parse_average_clock, parse_cpu_model, parse_first_u64, parse_loadavg,
    parse_lscpu_value, parse_meminfo_values, required_section, split_sections,
};
use crate::ssh::thermal_monitor::{self, ThermalMetric, ThermalProbe};
use crate::ssh::windows_monitor;
use ssh2::Session;
use std::collections::HashMap;

// Linux collectors only use /proc plus GNU coreutils/procps/util-linux
// (`df -P -T -B1`, `nproc`, `lscpu`, `ps --sort`), which Debian/Ubuntu, RHEL/
// Fedora, openSUSE, Arch and Gentoo all ship; BusyBox-only hosts degrade to
// the /proc sections. The distribution name comes from os-release(5).

/// `who` reads utmp, which newer systemd distributions (openSUSE Tumbleweed
/// among them) no longer write, so an empty answer falls back to logind's
/// sessions, one `key=value` block per session.
const USERS_COMMAND: &str = "out=$(LC_ALL=C who 2>/dev/null); if [ -n \"$out\" ]; then printf '%s\\n' \"$out\"; elif command -v loginctl >/dev/null 2>&1; then echo __LOGINCTL__; for s in $(loginctl list-sessions --no-legend 2>/dev/null | awk '{print $1}'); do loginctl show-session \"$s\" -p Name -p TTY -p RemoteHost -p Timestamp -p Class 2>/dev/null; echo; done; fi; true";

const LOGINCTL_MARKER: &str = "__LOGINCTL__";

/// Seconds allowed for one amd-smi or rocm-smi call over SSH.
pub(crate) const AMD_SMI_BUDGET_SECS: u64 = 8;

pub(super) fn linux_static_command() -> String {
    format!(
        "printf '__HOSTNAME__\\n'; hostname 2>/dev/null || uname -n 2>/dev/null || true; \
         printf '\\n__OS_RELEASE__\\n'; {os_release}; \
         printf '\\n__CPUINFO__\\n'; cat /proc/cpuinfo 2>/dev/null || true; \
         printf '\\n__NPROC_ALL__\\n'; nproc --all 2>/dev/null || true; \
         printf '\\n__NPROC_ONLINE__\\n'; nproc 2>/dev/null || true; \
         printf '\\n__LSCPU__\\n'; lscpu 2>/dev/null || true",
        os_release = OS_RELEASE_COMMAND,
    )
}

pub(super) fn linux_telemetry_command() -> String {
    format!(
        "printf '__PROC_STAT__\\n'; cat /proc/stat 2>/dev/null || true; \
         printf '\\n__LOADAVG__\\n'; cat /proc/loadavg 2>/dev/null || true; \
         printf '\\n__CPU_MHZ__\\n'; grep '^cpu MHz' /proc/cpuinfo 2>/dev/null || true; \
         printf '\\n__MEMINFO__\\n'; cat /proc/meminfo 2>/dev/null || true; \
         printf '\\n__DF__\\n'; df -P -T -B1 2>/dev/null || true; \
         printf '\\n__USERS__\\n'; {users}",
        users = USERS_COMMAND,
    )
}

/// Collects temperatures for a Linux or macOS host.
///
/// macOS costs no round trip: it answers from a pure function, because there is
/// no unprivileged command-line source to ask.
pub(super) fn collect_unix_thermal<F>(
    os: RemoteOs,
    thermal_probe: &mut Option<ThermalProbe>,
    errors: &mut TelemetryErrors,
    run: F,
) -> Option<ThermalMetric>
where
    F: Fn(&str) -> Result<String, String>,
{
    match os {
        RemoteOs::MacOs => Some(thermal_monitor::macos_thermal_unsupported()),
        RemoteOs::Linux => match thermal_monitor::collect_linux_thermal(thermal_probe, run) {
            Ok(metric) => Some(metric),
            Err(error) => {
                errors.thermal = Some(error);
                None
            }
        },
        RemoteOs::Windows => unreachable!("Windows temperatures are collected separately"),
    }
}

pub(super) fn parse_linux_static_output(output: &str) -> (HostStaticInfo, Option<OsRelease>) {
    let sections = split_sections(output);
    let hostname = sections
        .get("HOSTNAME")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let os_release = sections
        .get("OS_RELEASE")
        .and_then(|content| parse_os_release(content));
    let cpuinfo = sections.get("CPUINFO").map(String::as_str).unwrap_or("");
    let lscpu = sections.get("LSCPU").map(String::as_str).unwrap_or("");

    let total_cores = sections
        .get("NPROC_ALL")
        .and_then(|content| parse_first_u64(content))
        .or_else(|| parse_lscpu_cpu_count(lscpu))
        .or_else(|| parse_cpuinfo_processor_count(cpuinfo));
    let online_cores = sections
        .get("NPROC_ONLINE")
        .and_then(|content| parse_first_u64(content))
        .or_else(|| parse_lscpu_online_count(lscpu))
        .or(total_cores);
    let cpu_model = parse_cpu_model(cpuinfo).or_else(|| parse_lscpu_value(lscpu, "Model name"));
    let fallback_clock_ghz = parse_lscpu_cpu_mhz(lscpu).map(|mhz| mhz / 1000.0);

    (
        HostStaticInfo {
            hostname,
            cpu_model,
            total_cores,
            online_cores,
            fallback_clock_ghz,
        },
        os_release,
    )
}

pub(super) fn parse_batched_users(sections: &HashMap<String, String>) -> Vec<RemoteUserSession> {
    // `USERS_COMMAND` prints `__LOGINCTL__` when `who` is empty and logind is
    // available; `split_sections` splits that marker into its own section.
    if let Some(loginctl) = sections.get("LOGINCTL") {
        parse_loginctl_sessions(loginctl)
    } else if let Some(users) = sections.get("USERS") {
        parse_users_output(users)
    } else {
        Vec::new()
    }
}

pub(super) fn parse_linux_batched_telemetry(
    output: &str,
    static_info: Option<&HostStaticInfo>,
    previous_cpu: &mut Option<CpuStatSample>,
    errors: &mut TelemetryErrors,
) -> UnixBatchedTelemetry {
    let sections = split_sections(output);

    let cpu_result = required_section(&sections, "PROC_STAT")
        .and_then(parse_proc_stat_cpu_sample)
        .map(|current_cpu| {
            let usage_percent =
                previous_cpu.and_then(|previous| calculate_cpu_usage(previous, current_cpu));
            *previous_cpu = Some(current_cpu);

            let load = sections
                .get("LOADAVG")
                .map(|content| parse_loadavg(content))
                .unwrap_or((None, None, None));
            let cpu_mhz = sections.get("CPU_MHZ").map(String::as_str).unwrap_or("");
            let avg_clock_ghz = parse_average_clock(cpu_mhz)
                .or_else(|| static_info.and_then(|info| info.fallback_clock_ghz));

            CpuMetric {
                model_name: static_info.and_then(|info| info.cpu_model.clone()),
                usage_percent,
                load_avg1: load.0,
                load_avg5: load.1,
                load_avg15: load.2,
                total_cores: static_info.and_then(|info| info.total_cores),
                online_cores: static_info.and_then(|info| info.online_cores),
                avg_clock_ghz,
            }
        });
    let cpu = match cpu_result {
        Ok(metric) => Some(metric),
        Err(error) => {
            errors.cpu = Some(error);
            None
        }
    };

    let memory = match required_section(&sections, "MEMINFO").and_then(parse_meminfo) {
        Ok(metric) => Some(metric),
        Err(error) => {
            errors.memory = Some(error);
            None
        }
    };

    let disks = match required_section(&sections, "DF").and_then(parse_df_output) {
        Ok(disks) => sort_disks(disks),
        Err(error) => {
            errors.disk = Some(error);
            Vec::new()
        }
    };

    let users = parse_batched_users(&sections);

    UnixBatchedTelemetry {
        hostname: static_info.and_then(|info| info.hostname.clone()),
        cpu,
        memory,
        disks,
        users,
    }
}

pub(super) fn parse_macos_batched_telemetry(
    output: &str,
    static_info: Option<&HostStaticInfo>,
    errors: &mut TelemetryErrors,
) -> UnixBatchedTelemetry {
    let sections = split_sections(output);

    let cpu = match macos_monitor::parse_macos_cpu_sections(&sections, static_info) {
        Ok(metric) => Some(metric),
        Err(error) => {
            errors.cpu = Some(error);
            None
        }
    };
    let memory = match macos_monitor::parse_macos_memory_sections(&sections) {
        Ok(metric) => Some(metric),
        Err(error) => {
            errors.memory = Some(error);
            None
        }
    };
    let disks = match macos_monitor::parse_macos_disk_sections(&sections) {
        Ok(disks) => sort_disks(disks),
        Err(error) => {
            errors.disk = Some(error);
            Vec::new()
        }
    };
    let users = parse_batched_users(&sections);

    UnixBatchedTelemetry {
        hostname: static_info.and_then(|info| info.hostname.clone()),
        cpu,
        memory,
        disks,
        users,
    }
}

pub(super) fn collect_unix_core<F>(
    os: RemoteOs,
    previous_cpu: &mut Option<CpuStatSample>,
    os_release: &mut Option<Option<OsRelease>>,
    host_static: &mut Option<HostStaticInfo>,
    errors: &mut TelemetryErrors,
    run_non_login: F,
) -> UnixBatchedTelemetry
where
    F: Fn(&str) -> Result<String, String>,
{
    if host_static.is_none() {
        match os {
            RemoteOs::Linux => {
                if let Ok(output) = run_non_login(&linux_static_command()) {
                    let (info, release) = parse_linux_static_output(&output);
                    *host_static = Some(info);
                    if os_release.is_none() {
                        *os_release = Some(release);
                    }
                }
            }
            RemoteOs::MacOs => {
                if let Ok(output) = run_non_login(macos_monitor::MACOS_STATIC_COMMAND) {
                    *host_static = Some(macos_monitor::parse_macos_static_output(&output));
                }
            }
            RemoteOs::Windows => unreachable!("Windows telemetry is collected separately"),
        }
    }

    let dynamic_cmd = match os {
        RemoteOs::Linux => linux_telemetry_command(),
        RemoteOs::MacOs => macos_monitor::MACOS_TELEMETRY_COMMAND.to_string(),
        RemoteOs::Windows => unreachable!("Windows telemetry is collected separately"),
    };

    match run_non_login(&dynamic_cmd) {
        Ok(output) => match os {
            RemoteOs::Linux => {
                parse_linux_batched_telemetry(&output, host_static.as_ref(), previous_cpu, errors)
            }
            RemoteOs::MacOs => {
                parse_macos_batched_telemetry(&output, host_static.as_ref(), errors)
            }
            RemoteOs::Windows => unreachable!("Windows telemetry is collected separately"),
        },
        Err(error) => {
            // Leave hostname as None on transport failure so `telemetry_all_failed`
            // triggers reconnection even when `host_static` was cached earlier.
            errors.cpu = Some(error.clone());
            errors.memory = Some(error.clone());
            errors.disk = Some(error.clone());
            errors.users = Some(error);
            UnixBatchedTelemetry::default()
        }
    }
}

/// rocm-smi is tried first where it exists; amd-smi covers hosts that only
/// ship the newer tool, and rocm-smi installs that fail or report no cards.
/// Both failing reports both reasons.
pub(super) fn collect_amd_metrics(
    probe: &GpuProbe,
    run: impl Fn(&str) -> Result<String, String>,
    metrics: &mut Vec<GpuMetric>,
    errors: &mut Vec<String>,
) {
    let rocm_error = if probe.rocm_smi {
        match run(&rocm_smi_command(probe)).and_then(|output| parse_rocm_smi_json(&output)) {
            Ok(mut found) => {
                metrics.append(&mut found);
                return;
            }
            Err(error) => Some(error),
        }
    } else {
        None
    };
    if probe.amd_smi {
        match run(&amd_smi_metric_command(probe))
            .and_then(|output| parse_amd_smi_metric(&output, &probe.amd_smi_static))
        {
            Ok(found) => {
                metrics.extend(found);
                return;
            }
            Err(error) => errors.push(error),
        }
    }
    errors.extend(rocm_error);
}

/// Runs rocm-smi by the path the probe found it at: ROCm installs it under
/// /opt/rocm/bin, which is often missing from a non-interactive PATH.
fn rocm_smi_command(probe: &GpuProbe) -> String {
    format!(
        "{} --showproductname --showuniqueid --showuse --showmemuse --showmeminfo vram --showtemp --showpower --json 2>/dev/null",
        shell_quote(probe.rocm_smi_path.as_deref().unwrap_or("rocm-smi"))
    )
}

/// Detects available GPU tools once per connection (cached in `probe`), then
/// collects metrics from every detected vendor and concatenates them.
pub(crate) fn collect_gpu_metrics(
    session: &Session,
    os: RemoteOs,
    probe: &mut Option<GpuProbe>,
) -> Result<Vec<GpuMetric>, String> {
    if probe.is_none() {
        *probe = Some(detect_gpu_probe(session, os));
    }
    let probe = probe.as_ref().expect("probe is populated above");
    collect_gpu_metrics_with(session, os, probe)
}

/// Finds the GPU tools on a host. Callers cache the result per connection.
pub(crate) fn detect_gpu_probe(session: &Session, os: RemoteOs) -> GpuProbe {
    if os == RemoteOs::Windows {
        return run_remote_command_for(session, os, windows_monitor::WINDOWS_GPU_PROBE_COMMAND)
            .map(|output| windows_monitor::parse_windows_gpu_probe(&output))
            .unwrap_or_default();
    }
    let mut detected = run_remote_command(session, GPU_PROBE_COMMAND)
        .map(|output| parse_gpu_probe(&output))
        .unwrap_or_default();
    if detected.xpu_smi {
        detected.xpu_devices = run_remote_command(session, XPU_DISCOVERY_COMMAND)
            .map(|output| parse_xpu_discovery(&output))
            .unwrap_or_default();
    }
    if detected.amd_smi {
        // amd-smi is a Python tool that can take seconds to start.
        detected.amd_smi_static = run_remote_command_with_budget(
            session,
            &amd_smi_static_command(&detected),
            AMD_SMI_BUDGET_SECS,
        )
        .map(|output| parse_amd_smi_static(&output))
        .unwrap_or_default();
    }
    detected
}

fn collect_gpu_metrics_with(
    session: &Session,
    os: RemoteOs,
    probe: &GpuProbe,
) -> Result<Vec<GpuMetric>, String> {
    if !probe.any() {
        return Err(
            "No GPU monitoring source found (nvidia-smi / rocm-smi / amd-smi / xpu-smi / intel_gpu_top / macOS ioreg / Windows GPU counters)"
                .to_string(),
        );
    }

    if os == RemoteOs::Windows {
        return collect_windows_gpu_metrics(session, probe);
    }

    let mut metrics = Vec::new();
    let mut errors = Vec::new();

    if probe.apple {
        match run_remote_command(session, macos_monitor::MACOS_GPU_COMMAND)
            .and_then(|output| macos_monitor::parse_macos_gpu_output(&output))
        {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }

    if probe.nvidia {
        match run_remote_command(session, NVIDIA_SMI_QUERY)
            .and_then(|output| parse_nvidia_smi_csv(&output))
        {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }
    collect_amd_metrics(
        probe,
        |command| run_remote_command_with_budget(session, command, AMD_SMI_BUDGET_SECS),
        &mut metrics,
        &mut errors,
    );
    if probe.xpu_smi && !probe.xpu_devices.is_empty() {
        let command = xpu_stats_command(&probe.xpu_devices);
        match run_remote_command(session, &command) {
            Ok(output) => {
                let sections = split_sections(&output);
                for device in &probe.xpu_devices {
                    if let Some(stats) = sections
                        .get(&format!("XPU_{}", device.id))
                        .and_then(|section| parse_xpu_stats(section, device))
                    {
                        metrics.push(stats);
                    }
                }
            }
            Err(error) => errors.push(error),
        }
    }
    if probe.intel_gpu_top {
        let next_index = metrics.iter().map(|m| m.index + 1).max().unwrap_or(0);
        match run_remote_command(session, INTEL_GPU_TOP_COMMAND)
            .and_then(|output| parse_intel_gpu_top_stream(&output, next_index))
        {
            Ok(igpu) => metrics.push(igpu),
            Err(error) => errors.push(error),
        }
    }
    if os == RemoteOs::Linux && probe.linux_drm {
        let next_index = metrics.iter().map(|m| m.index + 1).max().unwrap_or(0);
        match run_remote_command(session, LINUX_DRM_GPU_COMMAND) {
            Ok(output) => {
                let found = parse_linux_drm_gpus(&output, next_index);
                append_uncovered_linux_drm(&mut metrics, found);
            }
            Err(error) => errors.push(error),
        }
    }

    if metrics.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(metrics)
}

pub(crate) fn collect_local_gpu_metrics(
    os: RemoteOs,
    probe: &mut Option<GpuProbe>,
) -> Result<Vec<GpuMetric>, String> {
    if probe.is_none() {
        let detected = if os == RemoteOs::Windows {
            run_local_command_for(os, windows_monitor::WINDOWS_GPU_PROBE_COMMAND)
                .map(|output| windows_monitor::parse_windows_gpu_probe(&output))
                .unwrap_or_default()
        } else {
            let mut detected = run_local_command_for(os, GPU_PROBE_COMMAND)
                .map(|output| parse_gpu_probe(&output))
                .unwrap_or_default();
            if detected.xpu_smi {
                detected.xpu_devices = run_local_command_for(os, XPU_DISCOVERY_COMMAND)
                    .map(|output| parse_xpu_discovery(&output))
                    .unwrap_or_default();
            }
            if detected.amd_smi {
                detected.amd_smi_static =
                    run_local_command_for(os, &amd_smi_static_command(&detected))
                        .map(|output| parse_amd_smi_static(&output))
                        .unwrap_or_default();
            }
            detected
        };
        *probe = Some(detected);
    }
    let probe = probe.as_ref().expect("probe is populated above");
    if !probe.any() {
        return Err(
            "No GPU monitoring source found (nvidia-smi / rocm-smi / amd-smi / xpu-smi / intel_gpu_top / macOS ioreg / Windows GPU counters)"
                .to_string(),
        );
    }

    let mut metrics = Vec::new();
    let mut errors = Vec::new();
    if probe.apple {
        match run_local_command_for(os, macos_monitor::MACOS_GPU_COMMAND)
            .and_then(|output| macos_monitor::parse_macos_gpu_output(&output))
        {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }
    if probe.nvidia {
        match run_local_command_for(os, NVIDIA_SMI_QUERY)
            .and_then(|output| parse_nvidia_smi_csv(&output))
        {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }
    collect_amd_metrics(
        probe,
        |command| run_local_command_for(os, command),
        &mut metrics,
        &mut errors,
    );
    if probe.xpu_smi && !probe.xpu_devices.is_empty() {
        match run_local_command_for(os, &xpu_stats_command(&probe.xpu_devices)) {
            Ok(output) => {
                let sections = split_sections(&output);
                for device in &probe.xpu_devices {
                    if let Some(stats) = sections
                        .get(&format!("XPU_{}", device.id))
                        .and_then(|section| parse_xpu_stats(section, device))
                    {
                        metrics.push(stats);
                    }
                }
            }
            Err(error) => errors.push(error),
        }
    }
    if probe.intel_gpu_top {
        let next_index = metrics
            .iter()
            .map(|metric| metric.index + 1)
            .max()
            .unwrap_or(0);
        match run_local_command_for(os, INTEL_GPU_TOP_COMMAND)
            .and_then(|output| parse_intel_gpu_top_stream(&output, next_index))
        {
            Ok(metric) => metrics.push(metric),
            Err(error) => errors.push(error),
        }
    }
    if os == RemoteOs::Linux && probe.linux_drm {
        let next_index = metrics
            .iter()
            .map(|metric| metric.index + 1)
            .max()
            .unwrap_or(0);
        match run_local_command_for(os, LINUX_DRM_GPU_COMMAND) {
            Ok(output) => {
                let found = parse_linux_drm_gpus(&output, next_index);
                append_uncovered_linux_drm(&mut metrics, found);
            }
            Err(error) => errors.push(error),
        }
    }
    if os == RemoteOs::Windows {
        let needs_counters = probe
            .windows_adapters
            .iter()
            .any(|adapter| !(probe.nvidia && adapter.vendor == "nvidia"));
        if needs_counters {
            let next_index = metrics
                .iter()
                .map(|metric| metric.index + 1)
                .max()
                .unwrap_or(0);
            match run_local_command_for(os, windows_monitor::WINDOWS_GPU_COUNTERS_COMMAND)
                .and_then(|output| {
                    windows_monitor::parse_windows_gpu_counters(
                        &output,
                        &probe.windows_adapters,
                        probe.nvidia,
                        next_index,
                    )
                }) {
                Ok(mut found) => metrics.append(&mut found),
                Err(error) => errors.push(error),
            }
        }
    }

    if metrics.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(metrics)
}

/// Windows GPU collection: nvidia-smi works identically to Linux (full
/// fields); adapters it does not cover fall back to the WDDM performance
/// counters, which expose utilization and dedicated VRAM only.
fn collect_windows_gpu_metrics(
    session: &Session,
    probe: &GpuProbe,
) -> Result<Vec<GpuMetric>, String> {
    let mut metrics = Vec::new();
    let mut errors = Vec::new();

    if probe.nvidia {
        match run_remote_command_for(session, RemoteOs::Windows, NVIDIA_SMI_QUERY)
            .and_then(|output| parse_nvidia_smi_csv(&output))
        {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }

    let needs_counters = probe
        .windows_adapters
        .iter()
        .any(|adapter| !(probe.nvidia && adapter.vendor == "nvidia"));
    if needs_counters {
        let next_index = metrics
            .iter()
            .map(|metric| metric.index + 1)
            .max()
            .unwrap_or(0);
        match run_remote_command_for(
            session,
            RemoteOs::Windows,
            windows_monitor::WINDOWS_GPU_COUNTERS_COMMAND,
        )
        .and_then(|output| {
            windows_monitor::parse_windows_gpu_counters(
                &output,
                &probe.windows_adapters,
                probe.nvidia,
                next_index,
            )
        }) {
            Ok(mut found) => metrics.append(&mut found),
            Err(error) => errors.push(error),
        }
    }

    if metrics.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(metrics)
}

pub(super) fn parse_users_output(output: &str) -> Vec<RemoteUserSession> {
    match output.trim_start().strip_prefix(LOGINCTL_MARKER) {
        Some(rest) => parse_loginctl_sessions(rest),
        None => parse_who_output(output),
    }
}

/// Parses `loginctl show-session -p …` blocks. Only user sessions count, as
/// `who` would list them: greeters, lock screens and the per-user service
/// manager are skipped.
pub fn parse_loginctl_sessions(output: &str) -> Vec<RemoteUserSession> {
    output
        .split("\n\n")
        .filter_map(|block| {
            let mut name = None;
            let mut tty = None;
            let mut remote_host = None;
            let mut timestamp = None;
            let mut class = None;
            for line in block.lines() {
                let Some((key, value)) = line.trim().split_once('=') else {
                    continue;
                };
                let value = Some(value.trim().to_string()).filter(|value| !value.is_empty());
                match key {
                    "Name" => name = value,
                    "TTY" => tty = value,
                    "RemoteHost" => remote_host = value,
                    "Timestamp" => timestamp = value,
                    "Class" => class = value,
                    _ => {}
                }
            }
            if class
                .as_deref()
                .is_some_and(|class| !class.starts_with("user"))
            {
                return None;
            }
            Some(RemoteUserSession {
                user: name?,
                tty: tty.unwrap_or_else(|| "-".to_string()),
                login_time: timestamp
                    .as_deref()
                    .map(loginctl_login_time)
                    .unwrap_or_default(),
                from: remote_host,
            })
        })
        .collect()
}

/// `Sun 2026-10-25 09:12:33 KST` → `2026-10-25 09:12`, the GNU `who` form.
fn loginctl_login_time(timestamp: &str) -> String {
    let fields: Vec<&str> = timestamp.split_whitespace().collect();
    let date_index = fields.iter().position(|field| field.contains('-'));
    match date_index {
        Some(index) if index + 1 < fields.len() => {
            let time = fields[index + 1];
            format!("{} {}", fields[index], time.get(..5).unwrap_or(time))
        }
        _ => timestamp.to_string(),
    }
}

/// Parses `LC_ALL=C who` output. The login time column set varies between
/// GNU ("2026-07-15 09:12") and BSD ("Jul 15 09:12"), so it is kept as an
/// opaque string; the trailing "(host)" field becomes `from` when present.
pub fn parse_who_output(output: &str) -> Vec<RemoteUserSession> {
    output
        .lines()
        .filter_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 3 {
                return None;
            }
            let from = fields
                .last()
                .filter(|value| value.starts_with('(') && value.ends_with(')'))
                .map(|value| value[1..value.len() - 1].to_string());
            let time_end = if from.is_some() {
                fields.len() - 1
            } else {
                fields.len()
            };
            Some(RemoteUserSession {
                user: fields[0].to_string(),
                tty: fields[1].to_string(),
                login_time: fields[2..time_end].join(" "),
                from,
            })
        })
        .collect()
}

#[cfg(test)]
pub fn parse_cpu_command_output(
    output: &str,
    previous_cpu: &mut Option<CpuStatSample>,
) -> Result<CpuMetric, String> {
    let sections = split_sections(output);
    let proc_stat = required_section(&sections, "PROC_STAT")?;
    let current_cpu = parse_proc_stat_cpu_sample(proc_stat)?;
    let usage_percent =
        previous_cpu.and_then(|previous| calculate_cpu_usage(previous, current_cpu));
    *previous_cpu = Some(current_cpu);

    let load = sections
        .get("LOADAVG")
        .map(|content| parse_loadavg(content))
        .unwrap_or((None, None, None));
    let cpuinfo = sections.get("CPUINFO").map(String::as_str).unwrap_or("");
    let lscpu = sections.get("LSCPU").map(String::as_str).unwrap_or("");

    let total_cores = sections
        .get("NPROC_ALL")
        .and_then(|content| parse_first_u64(content))
        .or_else(|| parse_lscpu_cpu_count(lscpu))
        .or_else(|| parse_cpuinfo_processor_count(cpuinfo));
    let online_cores = sections
        .get("NPROC_ONLINE")
        .and_then(|content| parse_first_u64(content))
        .or_else(|| parse_lscpu_online_count(lscpu))
        .or(total_cores);

    Ok(CpuMetric {
        model_name: parse_cpu_model(cpuinfo).or_else(|| parse_lscpu_value(lscpu, "Model name")),
        usage_percent,
        load_avg1: load.0,
        load_avg5: load.1,
        load_avg15: load.2,
        total_cores,
        online_cores,
        avg_clock_ghz: parse_average_clock(cpuinfo)
            .or_else(|| parse_lscpu_cpu_mhz(lscpu).map(|mhz| mhz / 1000.0)),
    })
}

pub fn parse_proc_stat_cpu_sample(output: &str) -> Result<CpuStatSample, String> {
    let line = output
        .lines()
        .find(|line| line.starts_with("cpu "))
        .ok_or_else(|| "missing aggregate cpu row in /proc/stat".to_string())?;
    let values = line
        .split_whitespace()
        .skip(1)
        .map(|value| value.parse::<u64>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid numeric value in /proc/stat".to_string())?;

    if values.len() < 4 {
        return Err("not enough cpu columns in /proc/stat".to_string());
    }

    let idle = values.get(3).copied().unwrap_or(0) + values.get(4).copied().unwrap_or(0);
    let total = values.iter().sum();
    Ok(CpuStatSample { idle, total })
}

pub fn calculate_cpu_usage(previous: CpuStatSample, current: CpuStatSample) -> Option<f64> {
    let total_delta = current.total.checked_sub(previous.total)?;
    let idle_delta = current.idle.checked_sub(previous.idle)?;
    if total_delta == 0 {
        return None;
    }
    let active_delta = total_delta.saturating_sub(idle_delta);
    Some(((active_delta as f64 / total_delta as f64) * 100.0).clamp(0.0, 100.0))
}

pub fn parse_meminfo(output: &str) -> Result<MemoryMetric, String> {
    let values = parse_meminfo_values(output);

    let total = values
        .get("MemTotal")
        .copied()
        .ok_or_else(|| "missing MemTotal in /proc/meminfo".to_string())?;
    let free = values.get("MemFree").copied().unwrap_or(0);
    let available = values.get("MemAvailable").copied().unwrap_or_else(|| {
        free + values.get("Buffers").copied().unwrap_or(0)
            + values.get("Cached").copied().unwrap_or(0)
    });
    let used = total.saturating_sub(available);
    let swap_total = values.get("SwapTotal").copied().unwrap_or(0);
    let swap_free = values.get("SwapFree").copied().unwrap_or(0);
    let swap_used = swap_total.saturating_sub(swap_free);

    Ok(MemoryMetric {
        total_mi_b: Some(kib_to_mib(total)),
        used_mi_b: Some(kib_to_mib(used)),
        available_mi_b: Some(kib_to_mib(available)),
        free_mi_b: Some(kib_to_mib(free)),
        usage_percent: if total > 0 {
            Some((used as f64 / total as f64) * 100.0)
        } else {
            None
        },
        swap_total_mi_b: Some(kib_to_mib(swap_total)),
        swap_used_mi_b: Some(kib_to_mib(swap_used)),
        swap_free_mi_b: Some(kib_to_mib(swap_free)),
    })
}

pub fn parse_df_output(output: &str) -> Result<Vec<DiskMetric>, String> {
    let mut disks = Vec::new();
    for line in output
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 7 {
            continue;
        }
        let usage_percent = fields[5].trim_end_matches('%').parse::<f64>().ok();
        disks.push(DiskMetric {
            filesystem: fields[0].to_string(),
            fs_type: Some(fields[1].to_string()).filter(|value| !value.is_empty()),
            total_bytes: fields[2].parse::<u64>().ok(),
            used_bytes: fields[3].parse::<u64>().ok(),
            available_bytes: fields[4].parse::<u64>().ok(),
            usage_percent,
            mount_point: fields[6..].join(" "),
        });
    }

    if disks.is_empty() {
        return Err("df returned no parseable disk rows".to_string());
    }

    Ok(disks)
}

pub fn sort_disks(mut disks: Vec<DiskMetric>) -> Vec<DiskMetric> {
    disks.sort_by(|a, b| {
        disk_priority(&a.mount_point)
            .cmp(&disk_priority(&b.mount_point))
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });
    disks
}

fn parse_cpuinfo_processor_count(cpuinfo: &str) -> Option<u64> {
    let count = cpuinfo
        .lines()
        .filter(|line| {
            line.split_once(':')
                .map(|(key, _)| key.trim() == "processor")
                .unwrap_or(false)
        })
        .count();
    (count > 0).then_some(count as u64)
}

fn parse_lscpu_cpu_count(lscpu: &str) -> Option<u64> {
    parse_lscpu_value(lscpu, "CPU(s)").and_then(|value| value.parse::<u64>().ok())
}

fn parse_lscpu_online_count(lscpu: &str) -> Option<u64> {
    parse_lscpu_value(lscpu, "On-line CPU(s) list").and_then(|value| parse_cpu_list_count(&value))
}

fn parse_lscpu_cpu_mhz(lscpu: &str) -> Option<f64> {
    parse_lscpu_value(lscpu, "CPU MHz")
        .or_else(|| parse_lscpu_value(lscpu, "CPU max MHz"))
        .and_then(|value| value.parse::<f64>().ok())
}

fn parse_cpu_list_count(value: &str) -> Option<u64> {
    let mut count = 0_u64;
    for part in value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        if let Some((start, end)) = part.split_once('-') {
            let start = start.trim().parse::<u64>().ok()?;
            let end = end.trim().parse::<u64>().ok()?;
            count += end.checked_sub(start)? + 1;
        } else {
            part.parse::<u64>().ok()?;
            count += 1;
        }
    }
    Some(count)
}

pub(super) fn disk_priority(mount_point: &str) -> u8 {
    match mount_point {
        "/" => 0,
        path if path == "/home" || path.starts_with("/home/") => 10,
        path if path == "/data" || path.starts_with("/data/") => 20,
        path if path == "/mnt" || path.starts_with("/mnt/") => 30,
        path if path == "/media" || path.starts_with("/media/") => 40,
        // Windows drive letters sort ahead of "other"; the alphabetical
        // tiebreak in sort_disks puts C:\ first among them.
        path if is_windows_drive(path) => 50,
        _ => 100,
    }
}

fn is_windows_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}
