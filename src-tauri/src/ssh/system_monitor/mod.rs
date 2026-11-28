mod exec;
mod linux;
#[cfg(test)]
mod tests;
mod types;

#[allow(unused_imports)]
pub(crate) use exec::{
    detect_remote_os, local_os, native_remote_path, now_epoch_seconds, remote_join,
    run_local_command_for, run_local_command_with_timeout, run_remote_command,
    run_remote_command_for, run_remote_command_with_budget, run_remote_command_with_input,
    shell_quote, windows_encoded_command, windows_script_needs_upload,
    write_remote_file_atomically, WindowsInvocation, WINDOWS_CMD_EXE_LIMIT,
    WINDOWS_COMMAND_TIMEOUT_MS,
};
#[allow(unused_imports)]
pub(crate) use linux::{
    collect_gpu_metrics, collect_local_gpu_metrics, detect_gpu_probe, AMD_SMI_BUDGET_SECS,
};
#[allow(unused_imports)]
pub use linux::{
    calculate_cpu_usage, parse_df_output, parse_loginctl_sessions, parse_meminfo,
    parse_proc_stat_cpu_sample, parse_who_output, sort_disks,
};
#[cfg(test)]
#[allow(unused_imports)]
pub use linux::parse_cpu_command_output;
#[allow(unused_imports)]
pub(crate) use types::{sanitize_settings, HostStaticInfo, RemoteOs};
#[allow(unused_imports)]
pub use types::{
    CpuMetric, CpuStatSample, DiskMetric, MemoryMetric, RemoteTelemetry, RemoteUserSession,
    SystemMonitorSettings, TelemetryErrors,
};

use crate::ssh::agent_monitor::{self, AgentMonitorState, AgentQuotaHistories};
use crate::ssh::gpu_monitor::GpuProbe;
use crate::ssh::os_release::OsRelease;
use crate::ssh::parse_util::split_sections;
use crate::ssh::session::{
    open_ssh_session, readable_connect_error, AgentQuotaRefreshes, AppState, SshTarget,
};
use crate::ssh::thermal_monitor::{self, ThermalProbe};
use crate::ssh::windows_monitor;
use chrono::{SecondsFormat, Utc};
use exec::{run_local_command_non_login, run_remote_command_non_login, COMMAND_TIMEOUT_MS};
use linux::{collect_unix_core, collect_unix_thermal};
use ssh2::Session;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use types::telemetry_all_failed;

#[tauri::command]
pub fn get_telemetry_settings(state: State<AppState>) -> Result<SystemMonitorSettings, String> {
    state
        .telemetry_settings
        .lock()
        .map(|settings| settings.clone())
        .map_err(|_| "Telemetry settings are unavailable".to_string())
}

#[tauri::command(async)]
pub fn update_telemetry_settings(
    state: State<AppState>,
    settings: SystemMonitorSettings,
) -> Result<SystemMonitorSettings, String> {
    let settings = sanitize_settings(settings);
    // Saved before the in-memory copy changes: the UI rolls back when this
    // fails, and the running monitors must not keep a value it rolled back.
    crate::ssh::local_fs::persist_telemetry_settings(&settings)?;
    let mut stored = state
        .telemetry_settings
        .lock()
        .map_err(|_| "Telemetry settings are unavailable".to_string())?;
    *stored = settings.clone();
    Ok(settings)
}

/// The monitoring settings saved by a previous run, or the defaults. A file
/// that cannot be read must not stop the app from starting.
pub fn load_persisted_settings() -> SystemMonitorSettings {
    match crate::ssh::local_fs::read_app_settings() {
        Ok(settings) => settings.telemetry.map(sanitize_settings).unwrap_or_default(),
        Err(error) => {
            eprintln!("GpuTerm: could not load telemetry settings: {error}");
            SystemMonitorSettings::default()
        }
    }
}

const RECONNECT_BACKOFF_INITIAL: Duration = Duration::from_secs(2);
const RECONNECT_BACKOFF_MAX: Duration = Duration::from_secs(60);
/// Consecutive polls where every section fails before the session is
/// considered dead and reopened.
const MAX_TOTAL_FAILURES: u32 = 2;

pub fn start(
    app: AppHandle,
    target: SshTarget,
    stop: Arc<AtomicBool>,
    settings: Arc<Mutex<SystemMonitorSettings>>,
    quota_refreshes: AgentQuotaRefreshes,
    quota_histories: AgentQuotaHistories,
) {
    thread::spawn(move || {
        let mut backoff = RECONNECT_BACKOFF_INITIAL;
        let history_key = format!(
            "ssh:{}@{}:{}",
            target.username,
            target.host.to_ascii_lowercase(),
            target.port
        );
        let mut agent_state = AgentMonitorState::default();
        agent_state.configure_agy_history(history_key, quota_histories);
        while !stop.load(Ordering::SeqCst) {
            // `connection` is bound per reconnect iteration, so its jump-host
            // tunnel (if any) is torn down before the next attempt.
            let connection = match open_ssh_session(&target) {
                Ok(connection) => connection,
                Err(error) => {
                    emit_connection_error_telemetry(
                        &app,
                        &target.session_id,
                        &readable_connect_error(&error),
                    );
                    // A server that wants a code will not stop wanting one;
                    // retry rarely rather than spin through backoff steps.
                    if error.starts_with(crate::ssh::kbdint::INTERACTIVE_AUTH_PREFIX) {
                        backoff = RECONNECT_BACKOFF_MAX;
                    }
                    sleep_with_stop_duration(backoff, &stop);
                    backoff = (backoff * 2).min(RECONNECT_BACKOFF_MAX);
                    continue;
                }
            };
            backoff = RECONNECT_BACKOFF_INITIAL;
            let session = connection.session();
            session.set_timeout(COMMAND_TIMEOUT_MS);

            let mut previous_cpu = None;
            let mut gpu_probe = None;
            // Bound per reconnect iteration, like `gpu_probe`: a newly loaded
            // sensor module or a hot-added drive is picked up on reconnect.
            let mut thermal_probe = None;
            // Outer None until read; the inner value is what the host reported.
            let mut os_release: Option<Option<OsRelease>> = None;
            let mut host_static: Option<HostStaticInfo> = None;
            let mut host_os: Option<RemoteOs> = None;
            let mut consecutive_total_failures = 0_u32;
            while !stop.load(Ordering::SeqCst) {
                let settings_snapshot = settings
                    .lock()
                    .map(|settings| settings.clone())
                    .unwrap_or_default();
                if host_os.is_none() {
                    // Not cached on failure so a dead transport keeps looking
                    // like total failure to the reconnect heuristic.
                    host_os = detect_remote_os(session);
                    if host_os == Some(RemoteOs::MacOs) && gpu_probe.is_none() {
                        gpu_probe = Some(GpuProbe {
                            apple: true,
                            ..GpuProbe::default()
                        });
                    }
                    if host_os == Some(RemoteOs::Windows) {
                        session.set_timeout(WINDOWS_COMMAND_TIMEOUT_MS);
                    }
                }
                apply_agent_quota_refreshes(&target.session_id, &quota_refreshes, &mut agent_state);
                let telemetry = collect_remote_telemetry(
                    &target,
                    session,
                    host_os.unwrap_or(RemoteOs::Linux),
                    &mut previous_cpu,
                    &mut gpu_probe,
                    &mut thermal_probe,
                    &mut os_release,
                    &mut host_static,
                    &mut agent_state,
                );
                let all_failed = telemetry_all_failed(&telemetry);
                consecutive_total_failures = if all_failed {
                    consecutive_total_failures + 1
                } else {
                    0
                };
                emit_telemetry(&app, telemetry);
                // One cycle where everything failed may be a busy host; ask
                // the server for a reply before waiting out a second cycle of
                // command timeouts.
                let transport_dead = all_failed
                    && !crate::ssh::session::connection_answers(&connection, Duration::from_secs(5));
                if transport_dead || consecutive_total_failures >= MAX_TOTAL_FAILURES {
                    // Every section failed repeatedly — the transport is
                    // likely dead. Drop the session and reconnect.
                    break;
                }
                sleep_with_stop(settings_snapshot.telemetry_interval_secs, &stop);
            }
        }
    });
}

/// Starts telemetry for a native local PTY. Unlike remote sessions this path
/// executes collectors directly on the host and never attempts an SSH
/// connection to localhost.
pub fn start_local(
    app: AppHandle,
    session_id: String,
    stop: Arc<AtomicBool>,
    settings: Arc<Mutex<SystemMonitorSettings>>,
    quota_refreshes: AgentQuotaRefreshes,
    quota_histories: AgentQuotaHistories,
) {
    thread::spawn(move || {
        let os = local_os();
        let mut previous_cpu = None;
        let mut agent_state = AgentMonitorState::default();
        agent_state.configure_agy_history(local_agent_history_key(), quota_histories);
        let mut gpu_probe = (os == RemoteOs::MacOs).then(|| GpuProbe {
            apple: true,
            ..GpuProbe::default()
        });
        // Bound for the thread's life, matching `gpu_probe`: a `modprobe
        // drivetemp` after start-up is picked up on restart, not mid-session.
        let mut thermal_probe = None;
        let mut os_release: Option<Option<OsRelease>> = None;
        let mut host_static: Option<HostStaticInfo> = None;

        while !stop.load(Ordering::SeqCst) {
            let settings_snapshot = settings
                .lock()
                .map(|settings| settings.clone())
                .unwrap_or_default();
            apply_agent_quota_refreshes(&session_id, &quota_refreshes, &mut agent_state);
            let telemetry = collect_local_telemetry(
                &session_id,
                os,
                &mut previous_cpu,
                &mut gpu_probe,
                &mut thermal_probe,
                &mut os_release,
                &mut host_static,
                &mut agent_state,
            );
            emit_telemetry(&app, telemetry);
            sleep_with_stop(settings_snapshot.telemetry_interval_secs, &stop);
        }
    });
}

fn local_agent_history_key() -> String {
    let username = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".to_string());
    let hostname = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "localhost".to_string());
    format!(
        "local:{}@{}",
        username.to_ascii_lowercase(),
        hostname.to_ascii_lowercase()
    )
}

fn apply_agent_quota_refreshes(
    session_id: &str,
    requests: &AgentQuotaRefreshes,
    state: &mut AgentMonitorState,
) {
    let providers = requests
        .lock()
        .ok()
        .and_then(|mut requests| requests.remove(session_id));
    if let Some(providers) = providers {
        for provider in providers {
            state.force_quota_refresh(&provider);
        }
    }
}

fn emit_connection_error_telemetry(app: &AppHandle, session_id: &str, error: &str) {
    emit_telemetry(
        app,
        RemoteTelemetry {
            session_id: session_id.to_string(),
            timestamp: timestamp(),
            hostname: None,
            cpu: None,
            memory: None,
            thermal: None,
            disks: Vec::new(),
            gpu: Vec::new(),
            users: Vec::new(),
            agents: Vec::new(),
            os_release: None,
            errors: TelemetryErrors {
                cpu: Some(format!("Telemetry SSH connection failed: {}", error)),
                memory: Some("Telemetry SSH connection failed".to_string()),
                disk: Some("Telemetry SSH connection failed".to_string()),
                gpu: Some("Telemetry SSH connection failed".to_string()),
                users: Some("Telemetry SSH connection failed".to_string()),
                agents: Some("Telemetry SSH connection failed".to_string()),
                // Left None on purpose: the five slots above already describe a
                // dead connection, and `telemetry_all_failed` must stay
                // independent of temperature.
                thermal: None,
            },
        },
    );
}

fn emit_telemetry(app: &AppHandle, telemetry: RemoteTelemetry) {
    if let Some(state) = app.try_state::<AppState>() {
        crate::ssh::telemetry_hub::observe(app, &state, &telemetry);
    }
    let _ = app.emit("remote-telemetry", telemetry);
}

#[allow(clippy::too_many_arguments)]
fn collect_remote_telemetry(
    target: &SshTarget,
    session: &Session,
    os: RemoteOs,
    previous_cpu: &mut Option<CpuStatSample>,
    gpu_probe: &mut Option<GpuProbe>,
    thermal_probe: &mut Option<ThermalProbe>,
    os_release: &mut Option<Option<OsRelease>>,
    host_static: &mut Option<HostStaticInfo>,
    agent_state: &mut AgentMonitorState,
) -> RemoteTelemetry {
    if os == RemoteOs::Windows {
        return collect_windows_telemetry(
            target,
            session,
            previous_cpu,
            gpu_probe,
            thermal_probe,
            agent_state,
        );
    }
    let mut errors = TelemetryErrors::default();

    let core = collect_unix_core(
        os,
        previous_cpu,
        os_release,
        host_static,
        &mut errors,
        |command| run_remote_command_non_login(session, command),
    );

    let thermal = collect_unix_thermal(os, thermal_probe, &mut errors, |command| {
        run_remote_command(session, command)
    });

    let gpu = match collect_gpu_metrics(session, os, gpu_probe) {
        Ok(metrics) => metrics,
        Err(error) => {
            errors.gpu = Some(error);
            Vec::new()
        }
    };

    let agents = match agent_monitor::collect_remote_agents(session, target, os, agent_state) {
        Ok(metrics) => metrics,
        Err(error) => {
            errors.agents = Some(error);
            Vec::new()
        }
    };

    RemoteTelemetry {
        session_id: target.session_id.clone(),
        timestamp: timestamp(),
        hostname: core.hostname,
        cpu: core.cpu,
        memory: core.memory,
        thermal,
        disks: core.disks,
        gpu,
        users: core.users,
        agents,
        os_release: os_release.clone().flatten(),
        errors,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_local_telemetry(
    session_id: &str,
    os: RemoteOs,
    previous_cpu: &mut Option<CpuStatSample>,
    gpu_probe: &mut Option<GpuProbe>,
    thermal_probe: &mut Option<ThermalProbe>,
    os_release: &mut Option<Option<OsRelease>>,
    host_static: &mut Option<HostStaticInfo>,
    agent_state: &mut AgentMonitorState,
) -> RemoteTelemetry {
    if os == RemoteOs::Windows {
        return collect_local_windows_telemetry(
            session_id,
            previous_cpu,
            gpu_probe,
            thermal_probe,
            agent_state,
        );
    }

    let mut errors = TelemetryErrors::default();
    let core = collect_unix_core(
        os,
        previous_cpu,
        os_release,
        host_static,
        &mut errors,
        |command| run_local_command_non_login(os, command),
    );

    let thermal = collect_unix_thermal(os, thermal_probe, &mut errors, |command| {
        run_local_command_for(os, command)
    });

    let gpu = collect_local_gpu_metrics(os, gpu_probe)
        .map_err(|error| errors.gpu = Some(error))
        .unwrap_or_default();
    let agents = agent_monitor::collect_local_agents(os, agent_state)
        .map_err(|error| errors.agents = Some(error))
        .unwrap_or_default();

    RemoteTelemetry {
        session_id: session_id.to_string(),
        timestamp: timestamp(),
        hostname: core.hostname,
        cpu: core.cpu,
        memory: core.memory,
        thermal,
        disks: core.disks,
        gpu,
        users: core.users,
        agents,
        os_release: os_release.clone().flatten(),
        errors,
    }
}

fn collect_local_windows_telemetry(
    session_id: &str,
    previous_cpu: &mut Option<CpuStatSample>,
    gpu_probe: &mut Option<GpuProbe>,
    thermal_probe: &mut Option<ThermalProbe>,
    agent_state: &mut AgentMonitorState,
) -> RemoteTelemetry {
    let mut errors = TelemetryErrors::default();
    let mut hostname = None;
    let mut cpu = None;
    let mut memory = None;
    let mut disks = Vec::new();
    let mut users = Vec::new();
    let mut thermal_zones = Vec::new();

    match run_local_command_for(
        RemoteOs::Windows,
        windows_monitor::WINDOWS_TELEMETRY_COMMAND,
    ) {
        Ok(output) => {
            let sections = split_sections(&output);
            hostname = sections
                .get("HOSTNAME")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty());
            match windows_monitor::parse_windows_cpu_output(&sections, previous_cpu) {
                Ok(metric) => cpu = Some(metric),
                Err(error) => errors.cpu = Some(error),
            }
            match windows_monitor::parse_windows_memory_output(&sections) {
                Ok(metric) => memory = Some(metric),
                Err(error) => errors.memory = Some(error),
            }
            match windows_monitor::parse_windows_disk_output(&sections) {
                Ok(found) => disks = sort_disks(found),
                Err(error) => errors.disk = Some(error),
            }
            users = sections
                .get("USERS")
                .map(|value| windows_monitor::parse_quser_output(value))
                .unwrap_or_default();
            thermal_zones = windows_monitor::parse_windows_thermal_zones(&sections);
        }
        Err(error) => {
            errors.cpu = Some(error.clone());
            errors.memory = Some(error.clone());
            errors.disk = Some(error.clone());
            errors.users = Some(error);
        }
    }

    let (thermal_metric, thermal_error) = thermal_monitor::collect_windows_thermal(
        thermal_probe,
        thermal_zones,
        Instant::now(),
        |command| run_local_command_for(RemoteOs::Windows, command),
    );
    let thermal = Some(thermal_metric);
    errors.thermal = thermal_error;

    let gpu = collect_local_gpu_metrics(RemoteOs::Windows, gpu_probe)
        .map_err(|error| errors.gpu = Some(error))
        .unwrap_or_default();
    let agents = agent_monitor::collect_local_agents(RemoteOs::Windows, agent_state)
        .map_err(|error| errors.agents = Some(error))
        .unwrap_or_default();
    RemoteTelemetry {
        session_id: session_id.to_string(),
        timestamp: timestamp(),
        hostname,
        cpu,
        memory,
        thermal,
        disks,
        gpu,
        users,
        agents,
        os_release: None,
        errors,
    }
}

/// Windows telemetry: one batched PowerShell invocation covers hostname, CPU,
/// memory, disks, and users (PowerShell start-up is too slow for one command
/// per section); GPUs keep their own commands like the Unix path.
fn collect_windows_telemetry(
    target: &SshTarget,
    session: &Session,
    previous_cpu: &mut Option<CpuStatSample>,
    gpu_probe: &mut Option<GpuProbe>,
    thermal_probe: &mut Option<ThermalProbe>,
    agent_state: &mut AgentMonitorState,
) -> RemoteTelemetry {
    let mut errors = TelemetryErrors::default();
    let mut hostname = None;
    let mut cpu = None;
    let mut memory = None;
    let mut disks = Vec::new();
    let mut users = Vec::new();
    let mut thermal_zones = Vec::new();

    match run_remote_command_for(
        session,
        RemoteOs::Windows,
        windows_monitor::WINDOWS_TELEMETRY_COMMAND,
    ) {
        Ok(output) => {
            let sections = split_sections(&output);
            hostname = sections
                .get("HOSTNAME")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty());
            match windows_monitor::parse_windows_cpu_output(&sections, previous_cpu) {
                Ok(metric) => cpu = Some(metric),
                Err(error) => errors.cpu = Some(error),
            }
            match windows_monitor::parse_windows_memory_output(&sections) {
                Ok(metric) => memory = Some(metric),
                Err(error) => errors.memory = Some(error),
            }
            match windows_monitor::parse_windows_disk_output(&sections) {
                Ok(found) => disks = sort_disks(found),
                Err(error) => errors.disk = Some(error),
            }
            users = sections
                .get("USERS")
                .map(|value| windows_monitor::parse_quser_output(value))
                .unwrap_or_default();
            thermal_zones = windows_monitor::parse_windows_thermal_zones(&sections);
        }
        Err(error) => {
            // The one batched command failing fails every section, so a dead
            // transport looks like total failure to the reconnect heuristic
            // exactly as it does on the Unix paths.
            errors.cpu = Some(error.clone());
            errors.memory = Some(error.clone());
            errors.disk = Some(error.clone());
            errors.users = Some(error);
        }
    }

    let (thermal_metric, thermal_error) = thermal_monitor::collect_windows_thermal(
        thermal_probe,
        thermal_zones,
        Instant::now(),
        |command| run_remote_command_for(session, RemoteOs::Windows, command),
    );
    let thermal = Some(thermal_metric);
    errors.thermal = thermal_error;

    let gpu = match collect_gpu_metrics(session, RemoteOs::Windows, gpu_probe) {
        Ok(metrics) => metrics,
        Err(error) => {
            errors.gpu = Some(error);
            Vec::new()
        }
    };
    let agents =
        match agent_monitor::collect_remote_agents(session, target, RemoteOs::Windows, agent_state)
        {
            Ok(metrics) => metrics,
            Err(error) => {
                errors.agents = Some(error);
                Vec::new()
            }
        };

    RemoteTelemetry {
        session_id: target.session_id.clone(),
        timestamp: timestamp(),
        hostname,
        cpu,
        memory,
        thermal,
        disks,
        gpu,
        users,
        agents,
        os_release: None,
        errors,
    }
}

fn sleep_with_stop(interval_secs: u64, stop: &AtomicBool) {
    sleep_with_stop_duration(Duration::from_secs(interval_secs.max(1)), stop);
}

fn sleep_with_stop_duration(duration: Duration, stop: &AtomicBool) {
    let ticks = (duration.as_millis() / 100).max(1);
    for _ in 0..ticks {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn timestamp() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}
