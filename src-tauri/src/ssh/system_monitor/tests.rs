use super::exec::{
    classify_uname, encode_powershell_script, local_collector_command, windows_local_script,
    WINDOWS_ENCODED_COMMAND_LIMIT,
};
use super::linux::{
    collect_amd_metrics, collect_unix_core, disk_priority, parse_linux_batched_telemetry,
    parse_linux_static_output, parse_users_output,
};
use super::types::{telemetry_all_failed, DEFAULT_INTERVAL_SECS};
use super::*;
use crate::ssh::os_release::parse_os_release;

fn telemetry_with(disks: Vec<DiskMetric>, errors: TelemetryErrors) -> RemoteTelemetry {
    RemoteTelemetry {
        session_id: "s".to_string(),
        timestamp: String::new(),
        hostname: None,
        cpu: None,
        memory: Some(MemoryMetric {
            total_mi_b: Some(1_000),
            used_mi_b: Some(250),
            available_mi_b: None,
            free_mi_b: None,
            usage_percent: Some(25.0),
            swap_total_mi_b: Some(200),
            swap_used_mi_b: Some(50),
            swap_free_mi_b: None,
        }),
        thermal: None,
        disks,
        gpu: Vec::new(),
        users: Vec::new(),
        agents: Vec::new(),
        os_release: None,
        errors,
    }
}

fn disk(mount: &str, fs_type: &str, usage: f64) -> DiskMetric {
    DiskMetric {
        filesystem: mount.to_string(),
        fs_type: Some(fs_type.to_string()),
        mount_point: mount.to_string(),
        total_bytes: None,
        used_bytes: None,
        available_bytes: None,
        usage_percent: Some(usage),
    }
}

#[test]
fn history_sample_skips_ignored_filesystems_and_failed_polls() {
    let telemetry = telemetry_with(
        vec![
            disk("/", "ext4", 40.0),
            disk("/run", "tmpfs", 99.0),
            disk("/data", "xfs", 70.0),
        ],
        TelemetryErrors::default(),
    );
    let sample = telemetry.history_sample(&["tmpfs".to_string()]).unwrap();
    assert_eq!(sample.disk_max_percent, Some(70.0));
    assert_eq!(sample.memory_percent, Some(25.0));
    assert_eq!(sample.swap_percent, Some(25.0));
    assert_eq!(sample.cpu_percent, None);

    let failed = RemoteTelemetry {
        memory: None,
        ..telemetry_with(
            Vec::new(),
            TelemetryErrors {
                cpu: Some("x".into()),
                memory: Some("x".into()),
                disk: Some("x".into()),
                agents: Some("x".into()),
                ..TelemetryErrors::default()
            },
        )
    };
    assert!(failed.history_sample(&[]).is_none());
}

#[test]
fn amd_metrics_fall_back_from_rocm_smi_to_amd_smi() {
    let amd_smi_json = r#"[{"gpu": 0, "usage": {"gfx_activity": 9}}]"#;
    let probe = |rocm_smi: bool, amd_smi: bool| GpuProbe {
        rocm_smi,
        amd_smi,
        ..GpuProbe::default()
    };
    let run = |rocm_output: &'static str| {
        move |command: &str| -> Result<String, String> {
            if command.contains("rocm-smi") {
                Ok(rocm_output.to_string())
            } else {
                Ok(amd_smi_json.to_string())
            }
        }
    };

    // Only amd-smi installed: it is used.
    let (mut metrics, mut errors) = (Vec::new(), Vec::new());
    collect_amd_metrics(&probe(false, true), run("{}"), &mut metrics, &mut errors);
    assert_eq!(metrics.len(), 1);
    assert_eq!(metrics[0].gpu_util_percent, Some(9.0));
    assert!(errors.is_empty());

    // rocm-smi reports no cards: amd-smi covers it, and no error remains.
    let (mut metrics, mut errors) = (Vec::new(), Vec::new());
    collect_amd_metrics(&probe(true, true), run("{}"), &mut metrics, &mut errors);
    assert_eq!(metrics.len(), 1);
    assert!(errors.is_empty(), "{errors:?}");

    // rocm-smi works: amd-smi is not run.
    let rocm = r#"{"card0": {"GPU use (%)": "50", "Card series": "MI100"}}"#;
    let (mut metrics, mut errors) = (Vec::new(), Vec::new());
    collect_amd_metrics(
        &probe(true, true),
        |command: &str| {
            assert!(command.contains("rocm-smi"), "amd-smi ran: {command}");
            Ok(rocm.to_string())
        },
        &mut metrics,
        &mut errors,
    );
    assert_eq!(metrics[0].gpu_util_percent, Some(50.0));

    // Both fail: both reasons are reported.
    let (mut metrics, mut errors) = (Vec::new(), Vec::new());
    collect_amd_metrics(
        &probe(true, true),
        |_: &str| Ok(String::new()),
        &mut metrics,
        &mut errors,
    );
    assert!(metrics.is_empty());
    assert_eq!(errors.len(), 2, "{errors:?}");
}

#[test]
fn saved_telemetry_settings_fill_gaps_and_are_sanitized() {
    // A partial object keeps the defaults for what it leaves out.
    let partial: SystemMonitorSettings =
        serde_json::from_str(r#"{"telemetryIntervalSecs":5}"#).unwrap();
    assert_eq!(partial.telemetry_interval_secs, 5);
    assert_eq!(partial.display_mode, "gpu-system");
    assert_eq!(
        partial.disk_ignore_fs_types,
        SystemMonitorSettings::default().disk_ignore_fs_types
    );

    // A hand-edited file cannot smuggle in an unsupported interval or mode.
    let edited = sanitize_settings(SystemMonitorSettings {
        telemetry_interval_secs: 7,
        display_mode: "bogus".to_string(),
        disk_ignore_fs_types: vec![" TmpFS ".to_string(), "".to_string()],
    });
    assert_eq!(edited.telemetry_interval_secs, DEFAULT_INTERVAL_SECS);
    assert_eq!(edited.display_mode, "gpu-system");
    assert_eq!(edited.disk_ignore_fs_types, vec!["tmpfs".to_string()]);
}

#[test]
fn windows_scripts_switch_to_upload_only_once_they_outgrow_the_inline_form() {
    // A short script stays inline: one round trip, no remote file.
    assert!(!windows_script_needs_upload("Write-Output 'hi'"));
    // The encoded form inflates by about 2.7x, so this crosses the bound.
    let large = "Write-Output 'x'\n".repeat(400);
    assert!(windows_encoded_command(&large).len() > WINDOWS_ENCODED_COMMAND_LIMIT);
    assert!(windows_script_needs_upload(&large));
}

#[test]
fn parses_proc_stat_cpu_sample() {
    let sample = parse_proc_stat_cpu_sample(
        "cpu  100 20 30 400 50 0 0 0 0 0\ncpu0 10 0 0 40 5 0 0 0 0 0",
    )
    .unwrap();
    assert_eq!(sample.total, 600);
    assert_eq!(sample.idle, 450);
}

#[test]
fn calculates_cpu_usage_from_deltas() {
    let previous = CpuStatSample {
        idle: 100,
        total: 200,
    };
    let current = CpuStatSample {
        idle: 150,
        total: 400,
    };
    assert_eq!(calculate_cpu_usage(previous, current).unwrap(), 75.0);
}

#[test]
fn parses_meminfo_and_used_is_total_minus_available() {
    let memory = parse_meminfo(
        "MemTotal:       262144000 kB\nMemFree:         1024000 kB\nMemAvailable:   131072000 kB\nSwapTotal:       8388608 kB\nSwapFree:        4194304 kB\n",
    )
    .unwrap();
    assert_eq!(memory.total_mi_b, Some(256000));
    assert_eq!(memory.available_mi_b, Some(128000));
    assert_eq!(memory.used_mi_b, Some(128000));
    assert_eq!(memory.swap_used_mi_b, Some(4096));
}

#[test]
fn parses_df_output() {
    let disks = parse_df_output(
        "Filesystem     Type 1-blocks Used Available Use% Mounted on\n/dev/sda1      ext4 1000 400 600 40% /\nserver:/data   nfs  2000 1000 1000 50% /data\n",
    )
    .unwrap();
    assert_eq!(disks.len(), 2);
    assert_eq!(disks[0].mount_point, "/");
    assert_eq!(disks[1].fs_type.as_deref(), Some("nfs"));
    assert_eq!(disks[1].usage_percent, Some(50.0));
}

#[test]
fn prioritizes_disk_mounts_without_filtering() {
    let disks = parse_df_output(
        "Filesystem Type 1-blocks Used Available Use% Mounted on\ntmpfs tmpfs 10 1 9 10% /run\n/dev/sdb1 xfs 100 20 80 20% /data\n/dev/sda1 ext4 100 30 70 30% /\n",
    )
    .unwrap();
    // Filtering by fs type is a frontend concern; the backend keeps every
    // mount so the "show hidden filesystems" toggle can reveal them.
    let sorted = sort_disks(disks);
    assert_eq!(sorted.len(), 3);
    assert_eq!(sorted[0].mount_point, "/");
    assert_eq!(sorted[1].mount_point, "/data");
    assert_eq!(sorted[2].mount_point, "/run");
}

#[test]
fn classifies_uname_output_per_os() {
    assert_eq!(classify_uname("Darwin"), Some(RemoteOs::MacOs));
    assert_eq!(classify_uname("Linux"), Some(RemoteOs::Linux));
    assert_eq!(classify_uname("FreeBSD"), Some(RemoteOs::Linux));
    // Git-for-Windows / MSYS / Cygwin run on a physical Windows host.
    assert_eq!(
        classify_uname("MINGW64_NT-10.0-19045"),
        Some(RemoteOs::Windows)
    );
    assert_eq!(
        classify_uname("MSYS_NT-10.0-22631"),
        Some(RemoteOs::Windows)
    );
    assert_eq!(
        classify_uname("CYGWIN_NT-10.0-19045"),
        Some(RemoteOs::Windows)
    );
    // Standalone Windows uname ports on the host PATH must not be
    // mistaken for Linux — they broke telemetry by routing a Windows
    // host to the POSIX command set.
    assert_eq!(classify_uname("Windows_NT"), Some(RemoteOs::Windows));
    assert_eq!(classify_uname("windows32"), Some(RemoteOs::Windows));
    assert_eq!(classify_uname("WindowsNT"), Some(RemoteOs::Windows));
    // Unknown flavours defer to the `ver` probe instead of guessing.
    assert_eq!(classify_uname("Haiku"), None);
}

#[test]
fn windows_drives_sort_after_unix_data_mounts() {
    let disks = parse_df_output(
        "Filesystem Type 1-blocks Used Available Use% Mounted on\nD:\\ ntfs 100 20 80 20% D:\\\nC:\\ ntfs 100 30 70 30% C:\\\n",
    )
    .unwrap();
    let sorted = sort_disks(disks);
    assert_eq!(sorted[0].mount_point, "C:\\");
    assert_eq!(sorted[1].mount_point, "D:\\");
    assert_eq!(disk_priority("C:\\"), 50);
    assert!(disk_priority("C:\\") < disk_priority("/run"));
    assert!(disk_priority("/") < disk_priority("C:\\"));
}

#[test]
fn encodes_powershell_script_as_utf16le_base64() {
    // "ab" → UTF-16LE 61 00 62 00 → base64 "YQBiAA==".
    assert_eq!(encode_powershell_script("ab"), "YQBiAA==");
}

#[test]
fn builds_noninteractive_utf8_windows_local_collector() {
    let process = local_collector_command(
        RemoteOs::Windows,
        "Write-Output '__HOSTNAME__'; Write-Output $env:COMPUTERNAME",
    );
    assert_eq!(
        std::path::Path::new(process.get_program())
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("powershell.exe")
    );
    let args = process
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    assert!(args
        .windows(2)
        .any(|pair| pair == ["-OutputFormat", "Text"]));
    assert!(args.iter().any(|arg| arg == "-NonInteractive"));
    assert!(args.iter().any(|arg| arg == "-EncodedCommand"));

    let wrapped = windows_local_script("Write-Output 'ok'");
    assert!(wrapped.contains("[Console]::OutputEncoding = $utf8"));
    assert!(wrapped.ends_with("Write-Output 'ok'"));
}

#[cfg(target_os = "windows")]
#[test]
fn executes_windows_local_collector_with_utf8_output() {
    let output =
        run_local_command_for(RemoteOs::Windows, "Write-Output '로컬 모니터링'").unwrap();
    assert_eq!(output.trim(), "로컬 모니터링");
}

#[cfg(not(target_os = "windows"))]
#[test]
fn executes_a_local_collector_without_ssh() {
    let output = run_local_command_for(local_os(), "printf local-telemetry").unwrap();
    assert_eq!(output, "local-telemetry");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
#[ignore = "requires host telemetry permissions unavailable in some sandboxes"]
fn collects_local_cpu_memory_and_disk_metrics_without_ssh() {
    let os = local_os();
    let mut previous_cpu = None;
    let mut gpu_probe = None;
    let mut thermal_probe = None;
    let mut os_release = None;
    let mut host_static = None;
    let mut agent_state = AgentMonitorState::default();
    let telemetry = collect_local_telemetry(
        "local-test",
        os,
        &mut previous_cpu,
        &mut gpu_probe,
        &mut thermal_probe,
        &mut os_release,
        &mut host_static,
        &mut agent_state,
    );

    assert!(telemetry.hostname.is_some());
    assert!(telemetry.cpu.is_some(), "{:?}", telemetry.errors.cpu);
    assert!(telemetry.memory.is_some(), "{:?}", telemetry.errors.memory);
    assert!(!telemetry.disks.is_empty(), "{:?}", telemetry.errors.disk);
}

#[test]
fn converts_mib_to_gib_for_display_math() {
    assert_eq!(mib_to_gib_for_test(262_144), 256.0);
}

#[test]
fn parses_full_cpu_command_output() {
    let output = "__PROC_STAT__\ncpu  100 0 0 100 0 0 0 0 0 0\n__LOADAVG__\n2.41 1.92 1.50 1/100 42\n__CPUINFO__\nprocessor : 0\nmodel name : Example CPU\ncpu MHz : 3800.000\nprocessor : 1\nmodel name : Example CPU\ncpu MHz : 3600.000\n__NPROC_ALL__\n2\n__NPROC_ONLINE__\n2\n__LSCPU__\nCPU(s): 2\nOn-line CPU(s) list: 0-1\nModel name: Example CPU\n";
    let mut previous = Some(CpuStatSample {
        idle: 50,
        total: 100,
    });
    let cpu = parse_cpu_command_output(output, &mut previous).unwrap();
    assert_eq!(cpu.model_name.as_deref(), Some("Example CPU"));
    assert_eq!(cpu.total_cores, Some(2));
    assert_eq!(cpu.online_cores, Some(2));
    assert_eq!(cpu.load_avg1, Some(2.41));
    assert_eq!(cpu.avg_clock_ghz, Some(3.7));
    assert_eq!(cpu.usage_percent, Some(50.0));
}

fn mib_to_gib_for_test(value: u64) -> f64 {
    value as f64 / 1024.0
}

#[test]
fn detects_total_telemetry_failure() {
    let mut telemetry = RemoteTelemetry {
        session_id: "session-test".to_string(),
        timestamp: String::new(),
        hostname: None,
        cpu: None,
        memory: None,
        disks: Vec::new(),
        gpu: Vec::new(),
        users: Vec::new(),
        agents: Vec::new(),
        os_release: None,
        errors: TelemetryErrors {
            cpu: Some("failed".to_string()),
            memory: Some("failed".to_string()),
            disk: Some("failed".to_string()),
            gpu: Some("failed".to_string()),
            users: Some("failed".to_string()),
            agents: Some("failed".to_string()),
            thermal: None,
        },
        thermal: None,
    };
    assert!(telemetry_all_failed(&telemetry));

    // A healthy hostname (or any section) means the transport is alive.
    telemetry.hostname = Some("node01".to_string());
    assert!(!telemetry_all_failed(&telemetry));
}

#[test]
fn temperature_never_influences_whether_the_transport_looks_alive() {
    // This is the load-bearing test of the temperature feature. Getting it
    // wrong breaks reconnection on precisely the hosts that need it most:
    //   * Feeding `thermal.is_some()` in would stop this predicate ever
    //     firing on macOS, which answers "unsupported" from a pure function
    //     with no command — so a dead macOS session would never reconnect.
    //   * Feeding `errors.thermal` in would suppress reconnects on WSL2,
    //     containers, and most Windows hosts, where having no sensors is a
    //     success with an `unsupported` list and therefore sets no error.
    let dead = |thermal, thermal_error| RemoteTelemetry {
        session_id: "session-test".to_string(),
        timestamp: String::new(),
        hostname: None,
        cpu: None,
        memory: None,
        thermal,
        disks: Vec::new(),
        gpu: Vec::new(),
        users: Vec::new(),
        agents: Vec::new(),
        os_release: None,
        errors: TelemetryErrors {
            cpu: Some("failed".to_string()),
            memory: Some("failed".to_string()),
            disk: Some("failed".to_string()),
            gpu: Some("failed".to_string()),
            users: Some("failed".to_string()),
            agents: Some("failed".to_string()),
            thermal: thermal_error,
        },
    };

    // A dead transport is still dead when temperatures were "collected"
    // (the macOS shape: `Some` without a single reading).
    assert!(telemetry_all_failed(&dead(
        Some(thermal_monitor::macos_thermal_unsupported()),
        None
    )));
    // And still dead when the temperature read also failed.
    assert!(telemetry_all_failed(&dead(
        None,
        Some("read failed".to_string())
    )));
    // And still dead with no thermal information at all.
    assert!(telemetry_all_failed(&dead(None, None)));

    // Conversely, a live transport that simply has no sensors must not look
    // dead — this is every WSL2 and container host.
    let mut alive = dead(Some(thermal_monitor::macos_thermal_unsupported()), None);
    alive.hostname = Some("wsl-host".to_string());
    assert!(!telemetry_all_failed(&alive));
}

#[test]
fn parses_who_output_variants() {
    let sessions = parse_who_output(
        "alice    pts/0        2026-07-15 09:12 (10.0.0.5)\nbob      tty1         2026-07-14 22:03\ncarol    pts/2        Jul 15 09:30 (workstation.local)\n",
    );
    assert_eq!(sessions.len(), 3);
    assert_eq!(sessions[0].user, "alice");
    assert_eq!(sessions[0].tty, "pts/0");
    assert_eq!(sessions[0].login_time, "2026-07-15 09:12");
    assert_eq!(sessions[0].from.as_deref(), Some("10.0.0.5"));
    assert_eq!(sessions[1].from, None);
    assert_eq!(sessions[1].login_time, "2026-07-14 22:03");
    assert_eq!(sessions[2].login_time, "Jul 15 09:30");
    assert_eq!(sessions[2].from.as_deref(), Some("workstation.local"));
}

/// Captured from openSUSE Tumbleweed (systemd 256), where `who` is empty.
const LOGINCTL_SESSIONS: &str = "__LOGINCTL__\nName=alice\nTTY=pts/0\nRemoteHost=10.0.0.5\nTimestamp=Sun 2026-10-25 09:12:33 KST\nClass=user\n\nName=gdm\nTTY=tty1\nRemoteHost=\nTimestamp=Sun 2026-10-25 08:00:01 KST\nClass=greeter\n\nName=bob\nTTY=\nRemoteHost=\nTimestamp=Sun 2026-10-25 10:00:00 KST\nClass=user-early\n\nName=alice\nTTY=\nRemoteHost=\nTimestamp=Sun 2026-10-25 09:12:30 KST\nClass=manager\n\n";

#[test]
fn falls_back_to_logind_sessions_without_utmp() {
    let sessions = parse_users_output(LOGINCTL_SESSIONS);
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0].user, "alice");
    assert_eq!(sessions[0].tty, "pts/0");
    assert_eq!(sessions[0].login_time, "2026-10-25 09:12");
    assert_eq!(sessions[0].from.as_deref(), Some("10.0.0.5"));
    // A session without a terminal or remote host still lists its user.
    assert_eq!(sessions[1].user, "bob");
    assert_eq!(sessions[1].tty, "-");
    assert_eq!(sessions[1].from, None);
}

#[test]
fn prefers_who_when_utmp_answers() {
    let sessions = parse_users_output("alice    pts/0        2026-10-25 09:12 (10.0.0.5)\n");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].login_time, "2026-10-25 09:12");
    assert!(parse_users_output("__LOGINCTL__\n").is_empty());
}

#[test]
fn serializes_os_release_only_when_known() {
    let mut telemetry = telemetry_with(Vec::new(), TelemetryErrors::default());
    let json = serde_json::to_value(&telemetry).unwrap();
    assert!(json.get("osRelease").is_none());
    telemetry.os_release = parse_os_release(
        "NAME=\"Fedora Linux\"\nID=fedora\nVERSION_ID=41\nPRETTY_NAME=\"Fedora Linux 41 (Server Edition)\"\n",
    );
    let json = serde_json::to_value(&telemetry).unwrap();
    assert_eq!(
        json["osRelease"]["prettyName"],
        "Fedora Linux 41 (Server Edition)"
    );
    assert_eq!(json["osRelease"]["id"], "fedora");
    assert_eq!(json["osRelease"]["versionId"], "41");
}

#[test]
fn parses_empty_who_output_as_no_sessions() {
    assert!(parse_who_output("").is_empty());
    assert!(parse_who_output("\n  \n").is_empty());
}

#[cfg(unix)]
#[test]
fn local_command_drains_large_stdout_and_stderr_without_pipe_deadlock() {
    let command = r#"awk 'BEGIN { s="0123456789abcdef0123456789abcdef"; for (i = 0; i < 4500; i++) { print s; print s > "/dev/stderr" } }'"#;
    let output = run_local_command_with_timeout(local_os(), command, Duration::from_secs(5))
        .expect("large output command should not deadlock");
    assert!(
        output.len() > 128 * 1024,
        "expected >128 KiB stdout, got {} bytes",
        output.len()
    );
}

#[cfg(unix)]
#[test]
fn local_command_still_times_out_and_cleans_up() {
    let error = run_local_command_with_timeout(local_os(), "sleep 5", Duration::from_millis(150))
        .expect_err("sleeping command should time out");
    assert!(error.contains("timed out"), "{error}");
}

#[test]
fn parses_linux_static_and_batched_telemetry_with_cached_invariants() {
    let static_output = "\
__HOSTNAME__
gpu-node-01
__OS_RELEASE__
NAME=\"Ubuntu\"
ID=ubuntu
VERSION_ID=\"24.04\"
PRETTY_NAME=\"Ubuntu 24.04 LTS\"
__CPUINFO__
processor : 0
model name : AMD EPYC 9654
processor : 1
model name : AMD EPYC 9654
__NPROC_ALL__
192
__NPROC_ONLINE__
190
__LSCPU__
CPU(s): 192
On-line CPU(s) list: 0-189
Model name: AMD EPYC 9654
CPU max MHz: 3700.0000
";
    let (static_info, os_release) = parse_linux_static_output(static_output);
    assert_eq!(static_info.hostname.as_deref(), Some("gpu-node-01"));
    assert_eq!(static_info.cpu_model.as_deref(), Some("AMD EPYC 9654"));
    assert_eq!(static_info.total_cores, Some(192));
    assert_eq!(static_info.online_cores, Some(190));
    assert_eq!(static_info.fallback_clock_ghz, Some(3.7));
    assert_eq!(os_release.as_ref().map(|r| r.id.as_str()), Some("ubuntu"));

    let dynamic_output = "\
__PROC_STAT__
cpu  100 0 0 100 0 0 0 0 0 0
__LOADAVG__
3.50 2.10 1.80 2/400 1234
__CPU_MHZ__
cpu MHz\t\t: 3200.000
cpu MHz\t\t: 3600.000
__MEMINFO__
MemTotal:       262144000 kB
MemFree:         1024000 kB
MemAvailable:   131072000 kB
SwapTotal:       8388608 kB
SwapFree:        4194304 kB
__DF__
Filesystem Type 1-blocks Used Available Use% Mounted on
/dev/nvme0n1p1 ext4 1000 400 600 40% /
server:/data nfs 2000 1000 1000 50% /data
__USERS__
alice    pts/0        2026-07-15 09:12 (10.0.0.5)
";
    let mut previous = Some(CpuStatSample {
        idle: 50,
        total: 100,
    });
    let mut errors = TelemetryErrors::default();
    let parsed = parse_linux_batched_telemetry(
        dynamic_output,
        Some(&static_info),
        &mut previous,
        &mut errors,
    );
    assert!(errors.cpu.is_none());
    assert!(errors.memory.is_none());
    assert!(errors.disk.is_none());
    assert_eq!(parsed.hostname.as_deref(), Some("gpu-node-01"));
    let cpu = parsed.cpu.unwrap();
    assert_eq!(cpu.model_name.as_deref(), Some("AMD EPYC 9654"));
    assert_eq!(cpu.total_cores, Some(192));
    assert_eq!(cpu.online_cores, Some(190));
    assert_eq!(cpu.usage_percent, Some(50.0));
    assert_eq!(cpu.load_avg1, Some(3.5));
    assert_eq!(cpu.avg_clock_ghz, Some(3.4));
    assert_eq!(parsed.memory.unwrap().used_mi_b, Some(128_000));
    assert_eq!(parsed.disks.len(), 2);
    assert_eq!(parsed.disks[0].mount_point, "/");
    assert_eq!(parsed.users.len(), 1);
    assert_eq!(parsed.users[0].user, "alice");

    // When __CPU_MHZ__ is absent (e.g. ARM64), fallback_clock_ghz from static info is used,
    // and __LOGINCTL__ inside __USERS__ still parses logind sessions.
    let loginctl_batch = format!(
        "__PROC_STAT__\ncpu  200 0 0 200 0 0 0 0 0 0\n__MEMINFO__\nMemTotal: 1024 kB\n__DF__\nFilesystem Type 1-blocks Used Available Use% Mounted on\n/dev/sda1 ext4 100 50 50 50% /\n__USERS__\n{LOGINCTL_SESSIONS}"
    );
    let mut errors = TelemetryErrors::default();
    let parsed = parse_linux_batched_telemetry(
        &loginctl_batch,
        Some(&static_info),
        &mut previous,
        &mut errors,
    );
    assert_eq!(parsed.cpu.unwrap().avg_clock_ghz, Some(3.7));
    assert_eq!(parsed.users.len(), 2);
    assert_eq!(parsed.users[0].user, "alice");
    assert_eq!(parsed.users[1].user, "bob");
}

#[test]
fn collect_unix_core_caches_static_probe_and_clears_hostname_on_failure() {
    let mut previous_cpu = None;
    let mut os_release = None;
    let mut host_static = None;
    let static_calls = std::cell::Cell::new(0usize);
    let dynamic_calls = std::cell::Cell::new(0usize);

    let static_output = "__HOSTNAME__\nnode01\n__OS_RELEASE__\nID=debian\nPRETTY_NAME=Debian\n__NPROC_ALL__\n8\n__NPROC_ONLINE__\n8\n";
    let dynamic_output = "__PROC_STAT__\ncpu 10 0 0 90 0 0 0 0 0 0\n__MEMINFO__\nMemTotal: 2048 kB\n__DF__\nFilesystem Type 1-blocks Used Available Use% Mounted on\n/dev/sda1 ext4 100 20 80 20% /\n__USERS__\n";

    for _ in 0..2 {
        let mut errors = TelemetryErrors::default();
        let core = collect_unix_core(
            RemoteOs::Linux,
            &mut previous_cpu,
            &mut os_release,
            &mut host_static,
            &mut errors,
            |cmd| {
                if cmd.contains("__HOSTNAME__") {
                    static_calls.set(static_calls.get() + 1);
                    Ok(static_output.to_string())
                } else {
                    dynamic_calls.set(dynamic_calls.get() + 1);
                    Ok(dynamic_output.to_string())
                }
            },
        );
        assert_eq!(core.hostname.as_deref(), Some("node01"));
    }
    assert_eq!(static_calls.get(), 1);
    assert_eq!(dynamic_calls.get(), 2);

    // If the transport later fails, hostname must be None so reconnect logic triggers.
    let mut errors = TelemetryErrors::default();
    let failed = collect_unix_core(
        RemoteOs::Linux,
        &mut previous_cpu,
        &mut os_release,
        &mut host_static,
        &mut errors,
        |_| Err("transport closed".to_string()),
    );
    assert!(failed.hostname.is_none());
    assert!(errors.cpu.is_some());
    assert!(errors.memory.is_some());
    assert!(errors.disk.is_some());
}
