use super::types::RemoteOs;
use base64::Engine as _;
use ssh2::Session;
use std::collections::hash_map::DefaultHasher;
use std::ffi::OsString;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::path::PathBuf;

pub(super) const COMMAND_TIMEOUT_SECS: u64 = 3;
pub(super) const COMMAND_TIMEOUT_MS: u32 = 3_000;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Windows PowerShell 5.1 cold-starts in 0.5–2 s and the batched telemetry
/// script samples counters for 500 ms, so Windows remotes get a longer
/// libssh2 session timeout than the Unix paths.
pub(crate) const WINDOWS_COMMAND_TIMEOUT_MS: u32 = 10_000;
/// Upper bound for one local collector run. Generous enough for a slow
/// PowerShell start-up, small enough that a wedged command cannot stall the
/// telemetry thread indefinitely.
const LOCAL_COMMAND_TIMEOUT: Duration = Duration::from_secs(15);
const LOCAL_COMMAND_POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Head-room so the remote `timeout` wrapper, not libssh2's read timeout,
/// is what bounds a command.
const SESSION_TIMEOUT_SLACK_MS: u64 = 3_000;

/// Ceiling for an `-EncodedCommand` wire command.
///
/// Windows OpenSSH runs exec requests through `cmd.exe` unless an administrator
/// changed `DefaultShell`, and cmd.exe's command line stops at 8,191 characters.
/// Base64 of UTF-16LE inflates a script by roughly 2.7x, so the all-providers
/// agent metadata scrape reached about 18,000 characters and failed outright,
/// while the Claude-only form sat at 98% of the limit. Scripts above this bound
/// are uploaded and run by path instead, which keeps the command near 120
/// characters no matter how large the script grows.
/// cmd.exe's hard command-line ceiling, which bounds anything sent inline.
pub(crate) const WINDOWS_CMD_EXE_LIMIT: usize = 8_191;

/// Inline commands stay well inside the ceiling so that growing a script does
/// not silently walk up to it again.
pub(super) const WINDOWS_ENCODED_COMMAND_LIMIT: usize = WINDOWS_CMD_EXE_LIMIT * 3 / 4;

pub(crate) fn local_os() -> RemoteOs {
    if cfg!(target_os = "windows") {
        RemoteOs::Windows
    } else if cfg!(target_os = "macos") {
        RemoteOs::MacOs
    } else {
        RemoteOs::Linux
    }
}

/// Two-stage probe run without the POSIX wrapper, since the remote shell
/// dialect is unknown until the OS is known.
pub(crate) fn detect_remote_os(session: &Session) -> Option<RemoteOs> {
    // Stage 1: uname answers for Linux, macOS, and MSYS/Cygwin environments.
    let (output, status) = run_raw_remote_command(session, "uname -s").ok()?;
    let name = output.trim();
    let uname_answered = status == 0 && !name.is_empty();
    if uname_answered {
        if let Some(os) = classify_uname(name) {
            return Some(os);
        }
    }
    // Stage 2: a Windows host whose default shell (cmd.exe or PowerShell) has
    // no uname — or whose uname port printed something stage 1 didn't
    // recognize. `cmd.exe /c ver` needs no quoting in either shell, and the
    // "Microsoft Windows" brand token survives localization.
    let (output, status) = run_raw_remote_command(session, "cmd.exe /c ver").ok()?;
    if status == 0 && output.contains("Windows") {
        return Some(RemoteOs::Windows);
    }
    // uname answered with an unknown Unix flavour and ver ruled out Windows.
    uname_answered.then_some(RemoteOs::Linux)
}

/// MSYS/Cygwin ports report `MINGW64_NT-…`/`CYGWIN_NT-…`; the physical host is
/// Windows and PowerShell yields correct disks/users/GPU data where the POSIX
/// emulation layer would not. Returns None for names it cannot place — the
/// caller then falls back to the `ver` probe rather than assuming Linux,
/// because standalone Windows uname ports (Gow prints "windows32", others
/// "Windows_NT") would otherwise route a Windows host to the POSIX commands.
pub(super) fn classify_uname(name: &str) -> Option<RemoteOs> {
    if name == "Darwin" {
        return Some(RemoteOs::MacOs);
    }
    if name.starts_with("MINGW")
        || name.starts_with("MSYS")
        || name.starts_with("CYGWIN")
        || name.to_lowercase().contains("windows")
    {
        return Some(RemoteOs::Windows);
    }
    matches!(
        name,
        "Linux" | "GNU/Linux" | "FreeBSD" | "OpenBSD" | "NetBSD" | "DragonFly" | "SunOS" | "AIX"
    )
    .then_some(RemoteOs::Linux)
}

pub(crate) fn run_remote_command(session: &Session, command: &str) -> Result<String, String> {
    run_remote_command_with_budget(session, command, COMMAND_TIMEOUT_SECS)
}

/// Runs a POSIX collector in a non-login `sh -c` shell so telemetry polls do
/// not pay the cost of sourcing login profiles every cycle.
pub(super) fn run_remote_command_non_login(
    session: &Session,
    command: &str,
) -> Result<String, String> {
    run_remote_command_inner(session, command, None, COMMAND_TIMEOUT_SECS, false)
}

/// Runs one POSIX collector with an explicit time budget.
///
/// The remote `timeout` wrapper and libssh2's own read timeout are raised
/// together: if the session timeout were left at the default it would fire
/// first, abandoning the channel mid-read and reporting a transport error
/// instead of the intended timeout. The session timeout is always restored, so
/// later calls keep the short default.
pub(crate) fn run_remote_command_with_budget(
    session: &Session,
    command: &str,
    budget_secs: u64,
) -> Result<String, String> {
    run_remote_command_with_input(session, command, None, budget_secs)
}

/// The same, writing `input` to the command's stdin and then closing it.
/// For secrets a script reads with `read`: unlike arguments or environment
/// variables, stdin is not visible to other users in `ps` or /proc.
pub(crate) fn run_remote_command_with_input(
    session: &Session,
    command: &str,
    input: Option<&[u8]>,
    budget_secs: u64,
) -> Result<String, String> {
    run_remote_command_inner(session, command, input, budget_secs, true)
}

fn run_remote_command_inner(
    session: &Session,
    command: &str,
    input: Option<&[u8]>,
    budget_secs: u64,
    login_shell: bool,
) -> Result<String, String> {
    // `timeout` is missing on macOS <= 12, so fall back to a bare shell there;
    // libssh2's session timeout still bounds the fallback branch.
    let quoted = shell_quote(command);
    let shell_flag = if login_shell { "-lc" } else { "-c" };
    let wrapped = format!(
        "command -v timeout >/dev/null 2>&1 && exec timeout {secs}s sh {flag} {quoted}; exec sh {flag} {quoted}",
        secs = budget_secs,
        flag = shell_flag,
        quoted = quoted
    );

    let previous_timeout = session.timeout();
    let session_timeout = budget_secs
        .saturating_mul(1000)
        .saturating_add(SESSION_TIMEOUT_SLACK_MS)
        .min(u32::MAX as u64) as u32;
    if session_timeout != previous_timeout {
        session.set_timeout(session_timeout);
    }
    let result = exec_remote_with_input(session, &wrapped, input);
    if session_timeout != previous_timeout {
        session.set_timeout(previous_timeout);
    }
    let (stdout, stderr, exit_status) = result?;

    if exit_status == 124 {
        return Err(format!(
            "telemetry command timed out after {}s",
            budget_secs
        ));
    }

    if exit_status != 0 {
        return Err(non_zero_exit_error(&stderr, exit_status));
    }

    Ok(stdout)
}

/// Dispatches by remote OS: the POSIX wrapper for Linux/macOS, PowerShell for
/// Windows.
pub(crate) fn run_remote_command_for(
    session: &Session,
    os: RemoteOs,
    command: &str,
) -> Result<String, String> {
    match os {
        RemoteOs::Linux | RemoteOs::MacOs => run_remote_command(session, command),
        RemoteOs::Windows => run_windows_remote_command(session, command),
    }
}

/// Executes one telemetry collector directly on the machine running GpuTerm.
/// Only stdout crosses into the parser and no shell output is exposed to the
/// terminal session itself.
pub(crate) fn run_local_command_for(os: RemoteOs, command: &str) -> Result<String, String> {
    run_local_command_with_timeout(os, command, LOCAL_COMMAND_TIMEOUT)
}

pub(super) fn run_local_command_non_login(os: RemoteOs, command: &str) -> Result<String, String> {
    run_local_command_inner(os, command, LOCAL_COMMAND_TIMEOUT, false)
}

fn spawn_pipe_reader<R: Read + Send + 'static>(
    pipe: Option<R>,
) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut reader) = pipe {
            reader.read_to_end(&mut buf)?;
        }
        Ok(buf)
    })
}

/// Runs a local collector with an upper bound on how long it may take.
///
/// `Command::output` waits forever, so one wedged collector (a hung mount, a
/// stuck PowerShell) would stall the telemetry thread for the life of the
/// session. The child is killed once the budget is gone. Stdout and stderr are
/// drained concurrently on reader threads so large output cannot deadlock in
/// the OS pipe buffer before `try_wait` observes exit.
pub(crate) fn run_local_command_with_timeout(
    os: RemoteOs,
    command: &str,
    timeout: Duration,
) -> Result<String, String> {
    run_local_command_inner(os, command, timeout, true)
}

fn run_local_command_inner(
    os: RemoteOs,
    command: &str,
    timeout: Duration,
    login_shell: bool,
) -> Result<String, String> {
    let mut child = local_collector_command_with_shell(os, command, login_shell)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to start local telemetry command: {}", error))?;

    let stdout_reader = spawn_pipe_reader(child.stdout.take());
    let stderr_reader = spawn_pipe_reader(child.stderr.take());

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = stdout_reader.join();
                    let _ = stderr_reader.join();
                    return Err(format!(
                        "local telemetry command timed out after {}s",
                        timeout.as_secs()
                    ));
                }
                thread::sleep(LOCAL_COMMAND_POLL_INTERVAL);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(format!("local telemetry command failed: {}", error));
            }
        }
    };

    let stdout = stdout_reader
        .join()
        .map_err(|_| "local telemetry stdout reader panicked".to_string())?
        .map_err(|error| format!("failed to read local telemetry stdout: {}", error))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "local telemetry stderr reader panicked".to_string())?
        .map_err(|error| format!("failed to read local telemetry stderr: {}", error))?;

    if !status.success() {
        return Err(non_zero_exit_error(
            &String::from_utf8_lossy(&stderr),
            status.code().unwrap_or(-1),
        ));
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}

#[cfg(test)]
pub(super) fn local_collector_command(os: RemoteOs, command: &str) -> Command {
    local_collector_command_with_shell(os, command, true)
}

fn local_collector_command_with_shell(
    os: RemoteOs,
    command: &str,
    login_shell: bool,
) -> Command {
    let process = match os {
        RemoteOs::Windows => {
            let mut process = Command::new(windows_powershell_executable());
            process
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-OutputFormat",
                    "Text",
                    "-EncodedCommand",
                ])
                .arg(encode_powershell_script(&windows_local_script(command)));
            process
        }
        RemoteOs::Linux | RemoteOs::MacOs => {
            let mut process = Command::new("sh");
            process.args([if login_shell { "-lc" } else { "-c" }, command]);
            process
        }
    };

    // GpuTerm is a Windows GUI-subsystem application. Without this flag every
    // local telemetry poll allocates a new console for powershell.exe, causing
    // one or more terminal windows to flash on screen every few seconds.
    #[cfg(target_os = "windows")]
    {
        let mut process = process;
        process.creation_flags(CREATE_NO_WINDOW);
        process
    }

    #[cfg(not(target_os = "windows"))]
    {
        process
    }
}

fn windows_powershell_executable() -> OsString {
    #[cfg(target_os = "windows")]
    {
        if let Some(system_root) = std::env::var_os("SystemRoot") {
            let executable = PathBuf::from(system_root)
                .join("System32")
                .join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe");
            if executable.is_file() {
                return executable.into_os_string();
            }
        }
    }
    OsString::from("powershell.exe")
}

pub(super) fn windows_local_script(script: &str) -> String {
    // PowerShell 5.1 otherwise writes redirected console output using the
    // active OEM code page. JSON containing a localized CPU, volume, user, or
    // process name can then become invalid when Rust decodes it. Force UTF-8
    // before any collector output is produced.
    format!(
        "$utf8 = New-Object System.Text.UTF8Encoding($false)\n\
         [Console]::OutputEncoding = $utf8\n\
         $OutputEncoding = $utf8\n\
         {}",
        script
    )
}

/// Joins an SFTP path. SFTP always uses forward slashes, including against
/// Windows OpenSSH.
pub(crate) fn remote_join(base: impl AsRef<Path>, child: &str) -> String {
    let base = base.as_ref().to_string_lossy().replace('\\', "/");
    let base = base.trim_end_matches('/');
    format!("{}/{}", base, child)
}

/// Converts an SFTP path to the form the host's own tools expect. Windows
/// OpenSSH reports `/C:/Users/...`, but a `-File` argument needs `C:/Users/...`.
pub(crate) fn native_remote_path(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'/' && bytes[2] == b':' {
        return path[1..].to_string();
    }
    path.to_string()
}

/// Writes a remote file through a temporary sibling, so a failed transfer cannot
/// leave a truncated or empty file where a working one was.
///
/// The rename needs a fallback because `ssh2::Sftp::rename` can never overwrite:
/// libssh2 pins SFTP to version 3 (`libssh2_sftp.h`, `LIBSSH2_SFTP_VERSION 3`)
/// and only sends the rename flags field at version 5 or later (`sftp.c`), so
/// `RenameFlags::OVERWRITE` is never transmitted to any server and a rename onto
/// an existing path fails with `SSH_FX_FAILURE`. OpenSSH's atomic
/// `posix-rename@openssh.com` extension exists in libssh2 but is not bound by
/// `libssh2-sys`, and `ssh2::Sftp` keeps its raw handle private, so unlinking
/// first is the only route. The complete contents are already on the remote
/// before the destination is touched, which is the property that matters.
pub(crate) fn write_remote_file_atomically(
    sftp: &ssh2::Sftp,
    path: &str,
    contents: &[u8],
) -> Result<(), String> {
    let temporary = format!("{}.gputerm-new", path);
    {
        let mut file = sftp
            .create(Path::new(&temporary))
            .map_err(|error| format!("failed to write {}: {}", temporary, error))?;
        file.write_all(contents)
            .map_err(|error| format!("failed to write {}: {}", temporary, error))?;
    }

    if sftp
        .rename(Path::new(&temporary), Path::new(path), None)
        .is_ok()
    {
        return Ok(());
    }
    // Absent is fine; this only clears the way for the retry.
    let _ = sftp.unlink(Path::new(path));
    sftp.rename(Path::new(&temporary), Path::new(path), None)
        .map_err(|error| {
            // The temporary file is deliberately left in place: it holds the
            // complete contents, so naming it lets the user recover.
            format!(
                "failed to replace {}: {}. The new file is at {}",
                path, error, temporary
            )
        })
}

fn run_windows_remote_command(session: &Session, script: &str) -> Result<String, String> {
    let wrapped = match windows_remote_invocation(session, script) {
        WindowsInvocation::Encoded(command) => command,
        WindowsInvocation::ScriptFile(path) => format!(
            "powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"{}\"",
            path
        ),
    };
    let (stdout, stderr, exit_status) = exec_remote(session, &wrapped)?;
    if exit_status != 0 {
        return Err(non_zero_exit_error(&stderr, exit_status));
    }
    Ok(stdout)
}

/// The full wire command for the inline form.
pub(crate) fn windows_encoded_command(script: &str) -> String {
    format!(
        "powershell.exe -NoProfile -NonInteractive -EncodedCommand {}",
        encode_powershell_script(script)
    )
}

/// Whether a script is too large to send inline and must be uploaded instead.
pub(crate) fn windows_script_needs_upload(script: &str) -> bool {
    windows_encoded_command(script).len() > WINDOWS_ENCODED_COMMAND_LIMIT
}

pub(crate) enum WindowsInvocation {
    Encoded(String),
    ScriptFile(String),
}

/// Chooses how to deliver a PowerShell script, preferring the single-round-trip
/// encoded form and falling back to it whenever the upload is not possible, so
/// this can never do worse than sending the command inline.
fn windows_remote_invocation(session: &Session, script: &str) -> WindowsInvocation {
    let encoded = windows_encoded_command(script);
    if !windows_script_needs_upload(script) {
        return WindowsInvocation::Encoded(encoded);
    }
    match upload_windows_script(session, script) {
        Ok(path) => WindowsInvocation::ScriptFile(path),
        Err(_) => WindowsInvocation::Encoded(encoded),
    }
}

/// Uploads the script under a content-addressed name and returns the path to run.
///
/// The name is derived from the contents, so an unchanged script is uploaded once
/// and later polls only pay for one `stat`.
fn upload_windows_script(session: &Session, script: &str) -> Result<String, String> {
    let sftp = session
        .sftp()
        .map_err(|error| format!("SFTP unavailable for script upload: {}", error))?;
    let home = sftp
        .realpath(Path::new("."))
        .map_err(|error| format!("failed to resolve the remote home directory: {}", error))?;
    let directory = remote_join(remote_join(&home, ".gputerm"), "scripts");

    let mut hasher = DefaultHasher::new();
    script.hash(&mut hasher);
    let path = remote_join(&directory, &format!("gputerm-{:016x}.ps1", hasher.finish()));

    // A UTF-8 BOM makes `-File` read the script unambiguously, keeping non-ASCII
    // content intact.
    let mut bytes = Vec::with_capacity(script.len() + 3);
    bytes.extend_from_slice(&[0xef, 0xbb, 0xbf]);
    bytes.extend_from_slice(script.as_bytes());

    // The name is content-addressed, so a matching size means this exact script
    // is already there. Repeat polls then cost one realpath and one stat.
    let already_uploaded = sftp
        .stat(Path::new(&path))
        .map(|stat| stat.size == Some(bytes.len() as u64))
        .unwrap_or(false);
    if !already_uploaded {
        for level in [remote_join(&home, ".gputerm"), directory.clone()] {
            if sftp.stat(Path::new(&level)).is_err() {
                sftp.mkdir(Path::new(&level), 0o700)
                    .map_err(|error| format!("failed to create {}: {}", level, error))?;
            }
        }
        write_remote_file_atomically(&sftp, &path, &bytes)?;
        prune_windows_scripts(&sftp, &directory);
    }
    Ok(native_remote_path(&path))
}

/// Drops uploaded scripts that no current GpuTerm version asks for any more.
fn prune_windows_scripts(sftp: &ssh2::Sftp, directory: &str) {
    let Ok(entries) = sftp.readdir(Path::new(directory)) else {
        return;
    };
    let cutoff = now_epoch_seconds().saturating_sub(7 * 24 * 60 * 60);
    for (path, stat) in entries {
        if stat.mtime.is_some_and(|mtime| mtime < cutoff) {
            let _ = sftp.unlink(&path);
        }
    }
}

pub(crate) fn now_epoch_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

pub(super) fn encode_powershell_script(script: &str) -> String {
    let utf16: Vec<u8> = script
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    base64::engine::general_purpose::STANDARD.encode(utf16)
}

/// Raw exec used only for OS detection, where the remote shell dialect is
/// still unknown; a non-zero exit is data, not an error.
fn run_raw_remote_command(session: &Session, command: &str) -> Result<(String, i32), String> {
    exec_remote(session, command).map(|(stdout, _, exit_status)| (stdout, exit_status))
}

/// Execs a wire-ready command and returns (stdout, stderr, exit status).
/// Output is decoded lossily: Windows hosts in particular may emit non-UTF-8
/// bytes for localized names, which must not fail the whole poll.
fn exec_remote(session: &Session, wire_command: &str) -> Result<(String, String, i32), String> {
    exec_remote_with_input(session, wire_command, None)
}

fn exec_remote_with_input(
    session: &Session,
    wire_command: &str,
    input: Option<&[u8]>,
) -> Result<(String, String, i32), String> {
    let mut channel = session
        .channel_session()
        .map_err(|error| format!("failed to open telemetry command channel: {}", error))?;
    channel
        .exec(wire_command)
        .map_err(|error| format!("failed to execute telemetry command: {}", error))?;
    if let Some(input) = input {
        channel
            .write_all(input)
            .and_then(|()| channel.flush())
            .map_err(|error| format!("failed to send command input: {}", error))?;
        // The script's `read` sees end of input instead of waiting for more.
        let _ = channel.send_eof();
    }

    let mut stdout = Vec::new();
    channel
        .read_to_end(&mut stdout)
        .map_err(|error| format!("failed to read telemetry command output: {}", error))?;

    let mut stderr = Vec::new();
    let _ = channel.stderr().read_to_end(&mut stderr);
    let _ = channel.wait_close();
    let exit_status = channel.exit_status().unwrap_or(-1);
    Ok((
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
        exit_status,
    ))
}

fn non_zero_exit_error(stderr: &str, exit_status: i32) -> String {
    if stderr.trim().is_empty() {
        format!("telemetry command exited with status {}", exit_status)
    } else {
        stderr.trim().to_string()
    }
}

pub(crate) fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
