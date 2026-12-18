#[cfg(windows)]
use std::num::NonZeroUsize;
#[cfg(any(target_os = "macos", test))]
use std::path::Path;

#[cfg(target_os = "macos")]
use sysinfo::UpdateKind;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VrcProcessStatus {
    pub is_game_running: bool,
    pub is_steamvr_running: bool,
}

pub struct ProcessStatusDetector {
    sys: System,
    #[cfg(windows)]
    process_handles: ProcessHandleCache<WindowsProcessHandle>,
}

impl ProcessStatusDetector {
    pub fn new() -> Self {
        Self {
            sys: System::new().expect("sysinfo supports this platform"),
            #[cfg(windows)]
            process_handles: ProcessHandleCache::default(),
        }
    }

    pub fn detect(&mut self) -> VrcProcessStatus {
        #[cfg(windows)]
        {
            let cached_status = self
                .process_handles
                .retain_running(WindowsProcessHandle::is_running);
            if cached_status.is_game_running && cached_status.is_steamvr_running {
                return cached_status;
            }

            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            self.process_handles.update_from_processes(
                self.sys
                    .processes()
                    .values()
                    .map(|process| (process.pid(), process.name().to_string_lossy())),
                WindowsProcessHandle::open,
            )
        }

        #[cfg(target_os = "macos")]
        {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let mut status = detect_process_status_from_names(
                self.sys
                    .processes()
                    .values()
                    .map(|process| process.name().to_string_lossy()),
            );
            if !status.is_game_running {
                let candidates: Vec<Pid> = self
                    .sys
                    .processes()
                    .values()
                    .filter(|process| is_macos_obelisk_candidate(&process.name().to_string_lossy()))
                    .map(|process| process.pid())
                    .collect();
                if !candidates.is_empty() {
                    self.sys.refresh_processes_specifics(
                        ProcessesToUpdate::Some(&candidates),
                        false,
                        ProcessRefreshKind::nothing()
                            .with_exe(UpdateKind::OnlyIfNotSet)
                            .with_cmd(UpdateKind::OnlyIfNotSet),
                    );
                    status.is_game_running = candidates.into_iter().any(|pid| {
                        self.sys.process(pid).is_some_and(|process| {
                            let name = process.name().to_string_lossy();
                            is_macos_obelisk_vrchat_process(
                                &name,
                                process.exe(),
                                &process_cmd(process),
                            )
                        })
                    });
                }
            }
            status
        }

        #[cfg(not(any(windows, target_os = "macos")))]
        {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            detect_process_status_from_names(
                self.sys
                    .processes()
                    .values()
                    .map(|process| process.name().to_string_lossy()),
            )
        }
    }
}

#[cfg(any(windows, test))]
struct ProcessHandleCache<H> {
    game: Option<H>,
    steamvr: Option<H>,
}

#[cfg(any(windows, test))]
impl<H> ProcessHandleCache<H> {
    fn retain_running(&mut self, mut is_running: impl FnMut(&H) -> bool) -> VrcProcessStatus {
        self.game = self.game.take().filter(|handle| is_running(handle));
        self.steamvr = self.steamvr.take().filter(|handle| is_running(handle));
        VrcProcessStatus {
            is_game_running: self.game.is_some(),
            is_steamvr_running: self.steamvr.is_some(),
        }
    }

    fn update_from_processes<I, S>(
        &mut self,
        processes: I,
        mut open_handle: impl FnMut(Pid) -> Option<H>,
    ) -> VrcProcessStatus
    where
        I: IntoIterator<Item = (Pid, S)>,
        S: AsRef<str>,
    {
        let mut status = VrcProcessStatus {
            is_game_running: self.game.is_some(),
            is_steamvr_running: self.steamvr.is_some(),
        };

        for (pid, name) in processes {
            let name = name.as_ref();
            if is_vrchat_process_name(name) {
                status.is_game_running = true;
                if self.game.is_none() {
                    self.game = open_handle(pid);
                }
            }
            if is_steamvr_process_name(name) {
                status.is_steamvr_running = true;
                if self.steamvr.is_none() {
                    self.steamvr = open_handle(pid);
                }
            }
            if self.game.is_some() && self.steamvr.is_some() {
                break;
            }
        }

        status
    }
}

#[cfg(any(windows, test))]
impl<H> Default for ProcessHandleCache<H> {
    fn default() -> Self {
        Self {
            game: None,
            steamvr: None,
        }
    }
}

#[cfg(windows)]
struct WindowsProcessHandle {
    handle: NonZeroUsize,
}

#[cfg(windows)]
impl WindowsProcessHandle {
    fn open(pid: Pid) -> Option<Self> {
        Self::open_with_access(SYNCHRONIZE, pid.as_u32())
    }

    fn open_with_access(access: u32, pid: u32) -> Option<Self> {
        let handle = unsafe { OpenProcess(access, false.into(), pid) };
        NonZeroUsize::new(handle as usize).map(|handle| Self { handle })
    }

    fn command_line(&self) -> Option<String> {
        use windows_sys::Wdk::System::Threading::{
            NtQueryInformationProcess, ProcessCommandLineInformation,
        };
        use windows_sys::Win32::Foundation::UNICODE_STRING;

        let handle = self.handle.get() as HANDLE;
        let mut length = 0u32;
        unsafe {
            NtQueryInformationProcess(
                handle,
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &mut length,
            );
        }
        if (length as usize) < std::mem::size_of::<UNICODE_STRING>() {
            return None;
        }
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        let status = unsafe {
            NtQueryInformationProcess(
                handle,
                ProcessCommandLineInformation,
                buffer.as_mut_ptr().cast(),
                length,
                &mut length,
            )
        };
        if status < 0 {
            return None;
        }
        let text = unsafe { &*buffer.as_ptr().cast::<UNICODE_STRING>() };
        if text.Buffer.is_null() || text.Length == 0 {
            return None;
        }
        let units =
            unsafe { std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2) };
        Some(String::from_utf16_lossy(units))
    }

    fn is_running(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.get() as HANDLE, 0) == WAIT_TIMEOUT }
    }
}

#[cfg(windows)]
impl Drop for WindowsProcessHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle.get() as HANDLE);
        }
    }
}

impl Default for ProcessStatusDetector {
    fn default() -> Self {
        Self::new()
    }
}

pub fn detect_process_status() -> VrcProcessStatus {
    ProcessStatusDetector::new().detect()
}

pub fn detect_game_running() -> bool {
    detect_process_status().is_game_running
}

pub fn detect_steamvr_running() -> bool {
    detect_process_status().is_steamvr_running
}

pub fn vrchat_process_ids() -> Vec<u32> {
    let mut sys = System::new().expect("sysinfo supports this platform");
    #[cfg(target_os = "macos")]
    {
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );
        let mut wsd_pids = Vec::new();
        let mut other_pids = Vec::new();
        for process in sys.processes().values() {
            let name = process.name().to_string_lossy();
            let pid = process.pid().as_u32();
            if is_vrchat_process_name(&name) {
                other_pids.push(pid);
                continue;
            }
            if is_macos_obelisk_vrchat_wsd(&name, process.exe()) {
                wsd_pids.push(pid);
            } else if is_macos_obelisk_candidate(&name)
                && is_macos_obelisk_vrchat_process(&name, process.exe(), &process_cmd(process))
            {
                other_pids.push(pid);
            }
        }
        if !wsd_pids.is_empty() {
            return wsd_pids;
        }
        other_pids
    }

    #[cfg(not(target_os = "macos"))]
    {
        sys.refresh_processes(ProcessesToUpdate::All, true);
        sys.processes()
            .values()
            .filter(|process| is_vrchat_process_name(&process.name().to_string_lossy()))
            .map(|process| process.pid().as_u32())
            .collect()
    }
}

#[cfg(target_os = "macos")]
pub fn macos_obelisk_supervisor_pids() -> Vec<u32> {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let mut pids = Vec::new();
    for process in sys.processes().values() {
        if !is_macos_obelisk_vrchat_wsd(&process.name().to_string_lossy(), process.exe()) {
            continue;
        }
        let Some(pid) = obelisk_supervisor_pid(process) else {
            continue;
        };
        let runs_vrchat = sys.process(Pid::from_u32(pid)).is_some_and(|supervisor| {
            extract_obelisk_vrchat_tokens(&process_cmd(supervisor)).is_some()
        });
        if runs_vrchat && !pids.contains(&pid) {
            pids.push(pid);
        }
    }
    pids
}

pub fn vrchat_launch_arguments() -> Option<String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

        vrchat_process_ids()
            .into_iter()
            .find_map(|pid| {
                WindowsProcessHandle::open_with_access(PROCESS_QUERY_LIMITED_INFORMATION, pid)?
                    .command_line()
            })
            .map(|command_line| relaunch_arguments(&command_line))
    }

    #[cfg(target_os = "macos")]
    {
        vrchat_process_ids()
            .into_iter()
            .find_map(vrchat_command_line_tokens)
            .map(relaunch_arguments_from_tokens)
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum LaunchProfileCheck {
    Available,
    AlreadyRunning { profile: u32 },
    Unknown,
}

pub fn check_launch_profile(launch_arguments: &str) -> LaunchProfileCheck {
    let running = vrchat_process_ids()
        .into_iter()
        .map(vrchat_command_line_tokens)
        .collect::<Vec<_>>();
    resolve_launch_profile(&command_line_tokens(launch_arguments), running)
}

fn resolve_launch_profile(
    launch_tokens: &[&str],
    running: impl IntoIterator<Item = Option<Vec<String>>>,
) -> LaunchProfileCheck {
    let mut running = running.into_iter().peekable();
    if running.peek().is_none() {
        return LaunchProfileCheck::Available;
    }
    let Some(profile) = launch_profile(launch_tokens.iter().copied()) else {
        return LaunchProfileCheck::Unknown;
    };
    let mut available = true;
    for tokens in running {
        let Some(running_profile) =
            tokens.and_then(|tokens| launch_profile(tokens.iter().map(String::as_str)))
        else {
            available = false;
            continue;
        };
        if running_profile == profile {
            return LaunchProfileCheck::AlreadyRunning { profile };
        }
    }
    if available {
        LaunchProfileCheck::Available
    } else {
        LaunchProfileCheck::Unknown
    }
}

fn launch_profile<'a>(tokens: impl IntoIterator<Item = &'a str>) -> Option<u32> {
    tokens
        .into_iter()
        .filter_map(|token| token.trim_matches('"').strip_prefix("--profile="))
        .last()
        .map_or(Some(0), |value| value.parse().ok())
}

#[cfg(windows)]
fn vrchat_command_line_tokens(pid: u32) -> Option<Vec<String>> {
    use windows_sys::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;

    let command_line =
        WindowsProcessHandle::open_with_access(PROCESS_QUERY_LIMITED_INFORMATION, pid)?
            .command_line()?;
    Some(
        command_line_tokens(&command_line)
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )
}

#[cfg(target_os = "linux")]
fn vrchat_command_line_tokens(pid: u32) -> Option<Vec<String>> {
    let command_line = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    Some(proc_command_line_tokens(&command_line))
}

#[cfg(target_os = "macos")]
fn vrchat_command_line_tokens(pid: u32) -> Option<Vec<String>> {
    let mut sys = System::new().expect("sysinfo supports this platform");
    let target = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[target]),
        false,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let process = sys.process(target)?;
    let name = process.name().to_string_lossy();
    if is_macos_obelisk_vrchat_wsd(&name, process.exe()) {
        let supervisor = Pid::from_u32(obelisk_supervisor_pid(process)?);
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[supervisor]),
            false,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet),
        );
        return extract_obelisk_vrchat_tokens(&process_cmd(sys.process(supervisor)?));
    }
    if is_macos_obelisk_candidate(&name) {
        return None;
    }
    let cmd = process_cmd(process);
    (!cmd.is_empty()).then_some(cmd)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn vrchat_command_line_tokens(_pid: u32) -> Option<Vec<String>> {
    None
}

#[cfg(target_os = "macos")]
fn process_cmd(process: &sysinfo::Process) -> Vec<String> {
    process
        .cmd()
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[cfg(target_os = "macos")]
fn obelisk_supervisor_pid(wsd: &sysinfo::Process) -> Option<u32> {
    obelisk_supervisor_pid_from_wsd_cmd(&process_cmd(wsd)).or_else(|| wsd.parent().map(Pid::as_u32))
}

#[cfg(any(target_os = "macos", test))]
fn is_macos_obelisk_candidate(name: &str) -> bool {
    name.eq_ignore_ascii_case("wsd") || name.eq_ignore_ascii_case("obelisk-steam-host")
}

#[cfg(any(target_os = "macos", test))]
fn is_macos_obelisk_vrchat_wsd(name: &str, exe: Option<&Path>) -> bool {
    if !name.eq_ignore_ascii_case("wsd") {
        return false;
    }
    let Some(exe) = exe else {
        return false;
    };
    let lowered = exe.to_string_lossy().to_ascii_lowercase();
    lowered.contains("obelisk-apps/vrchat/vrchat.app")
}

#[cfg(any(target_os = "macos", test))]
fn is_macos_obelisk_vrchat_process(name: &str, exe: Option<&Path>, cmd: &[String]) -> bool {
    if is_macos_obelisk_vrchat_wsd(name, exe) {
        return true;
    }
    if name.eq_ignore_ascii_case("obelisk-steam-host") {
        let is_engine = cmd.get(1).is_some_and(|arg| arg == "engine");
        let is_vrchat = cmd.iter().any(|arg| arg == "438100");
        return is_engine && is_vrchat;
    }
    false
}

#[cfg(any(target_os = "macos", test))]
fn obelisk_supervisor_pid_from_wsd_cmd(cmd: &[String]) -> Option<u32> {
    let dir_index = cmd.iter().position(|arg| arg == "--dir")?;
    let dir_value = cmd.get(dir_index + 1)?;
    dir_value.strip_prefix("obelisk-engine-")?.parse().ok()
}

#[cfg(any(target_os = "macos", test))]
fn extract_obelisk_vrchat_tokens(supervisor_cmd: &[String]) -> Option<Vec<String>> {
    let exe_index = supervisor_cmd.iter().position(|arg| {
        let lower = arg.to_ascii_lowercase();
        lower.ends_with("/start_protected_game.exe")
            || lower.ends_with("\\start_protected_game.exe")
            || lower.ends_with("/vrchat.exe")
            || lower.ends_with("\\vrchat.exe")
    })?;
    Some(supervisor_cmd[exe_index..].to_vec())
}

#[cfg(any(target_os = "linux", test))]
fn proc_command_line_tokens(command_line: &[u8]) -> Vec<String> {
    command_line
        .split(|byte| *byte == 0)
        .flat_map(|argument| {
            command_line_tokens(&String::from_utf8_lossy(argument))
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(any(windows, test))]
fn relaunch_arguments(command_line: &str) -> String {
    relaunch_arguments_from_tokens(command_line_tokens(command_line))
}

#[cfg(any(windows, target_os = "macos", test))]
fn relaunch_arguments_from_tokens<S: AsRef<str>>(tokens: impl IntoIterator<Item = S>) -> String {
    tokens
        .into_iter()
        .skip(1)
        .filter(|token| {
            let token = token.as_ref();
            !token.contains(char::is_whitespace)
                && !token.to_ascii_lowercase().contains("vrchat://")
                && !token.starts_with("--startup-begin-ts=")
        })
        .map(|token| token.as_ref().to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn command_line_tokens(command_line: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start = None;
    let mut quoted = false;
    for (index, character) in command_line.char_indices() {
        if character == '"' {
            quoted = !quoted;
        }
        if character.is_whitespace() && !quoted {
            if let Some(begin) = start.take() {
                tokens.push(&command_line[begin..index]);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(begin) = start {
        tokens.push(&command_line[begin..]);
    }
    tokens
}

#[cfg(target_os = "linux")]
pub fn linux_vrchat_process_id() -> Option<u32> {
    select_linux_vrchat_process_id(vrchat_process_ids(), |process_id| {
        std::fs::read(format!("/proc/{process_id}/environ")).ok()
    })
}

#[cfg(any(target_os = "linux", test))]
fn select_linux_vrchat_process_id(
    process_ids: Vec<u32>,
    mut read_environment: impl FnMut(u32) -> Option<Vec<u8>>,
) -> Option<u32> {
    const VRCHAT_COMPATDATA_MARKER: &[u8] = b"compatdata/438100";

    process_ids
        .iter()
        .copied()
        .find(|process_id| {
            read_environment(*process_id).is_some_and(|environment| {
                environment
                    .windows(VRCHAT_COMPATDATA_MARKER.len())
                    .any(|window| window == VRCHAT_COMPATDATA_MARKER)
            })
        })
        .or_else(|| process_ids.first().copied())
}

pub fn detect_legacy_vrcx_running() -> bool {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .any(|process| is_legacy_vrcx_process_name(&process.name().to_string_lossy()))
}

pub fn is_process_running(pid: u32) -> bool {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.process(Pid::from_u32(pid)).is_some()
}

fn is_legacy_vrcx_process_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("VRCX.exe") || name.eq_ignore_ascii_case("VRCX")
}

#[cfg(any(not(windows), test))]
fn detect_process_status_from_names<I, S>(names: I) -> VrcProcessStatus
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut status = VrcProcessStatus::default();
    for name in names {
        let name = name.as_ref();
        if !status.is_game_running && is_vrchat_process_name(name) {
            status.is_game_running = true;
        }
        if !status.is_steamvr_running && is_steamvr_process_name(name) {
            status.is_steamvr_running = true;
        }
        if status.is_game_running && status.is_steamvr_running {
            break;
        }
    }
    status
}

#[cfg(target_os = "linux")]
fn is_vrchat_process_name(name: &str) -> bool {
    name == "VRChat.exe"
}

#[cfg(not(target_os = "linux"))]
fn is_vrchat_process_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("VRChat.exe") || name.eq_ignore_ascii_case("VRChat")
}

#[cfg(target_os = "linux")]
fn is_steamvr_process_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "vrmonitor" | "vrserver" | "vrserver.exe" | "vrcompositor" | "monado-service"
    ) || normalized.ends_with("wivrn-server")
}

#[cfg(target_os = "macos")]
fn is_steamvr_process_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    normalized.starts_with("vrserver")
        || matches!(
            normalized.as_str(),
            "obeliskvrrenderer" | "obeliskalvrbridge"
        )
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn is_steamvr_process_name(name: &str) -> bool {
    name.as_bytes()
        .get(.."vrserver".len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"vrserver"))
}

#[cfg(test)]
mod tests {
    use super::{
        detect_process_status_from_names, is_legacy_vrcx_process_name, is_steamvr_process_name,
        is_vrchat_process_name, proc_command_line_tokens, relaunch_arguments,
        relaunch_arguments_from_tokens, resolve_launch_profile, select_linux_vrchat_process_id,
        LaunchProfileCheck, ProcessHandleCache,
    };
    use sysinfo::Pid;

    fn running(arguments: &[&str]) -> Option<Vec<String>> {
        Some(
            arguments
                .iter()
                .map(|argument| (*argument).to_owned())
                .collect(),
        )
    }

    #[test]
    fn launch_profile_is_available_when_no_vrchat_is_running() {
        assert_eq!(
            resolve_launch_profile(&["vrchat://launch?id=wrld_1:2"], []),
            LaunchProfileCheck::Available
        );
    }

    #[test]
    fn launch_without_profile_conflicts_with_a_running_default_profile() {
        assert_eq!(
            resolve_launch_profile(&["--no-vr"], [running(&["VRChat.exe", "--no-vr"])]),
            LaunchProfileCheck::AlreadyRunning { profile: 0 }
        );
    }

    #[test]
    fn launch_profile_conflicts_only_with_the_same_running_profile() {
        let processes = || {
            [
                running(&["VRChat.exe"]),
                running(&["VRChat.exe", "--profile=1"]),
            ]
        };

        assert_eq!(
            resolve_launch_profile(&["--profile=01"], processes()),
            LaunchProfileCheck::AlreadyRunning { profile: 1 }
        );
        assert_eq!(
            resolve_launch_profile(&["--profile=2"], processes()),
            LaunchProfileCheck::Available
        );
    }

    #[test]
    fn last_launch_profile_argument_wins() {
        assert_eq!(
            resolve_launch_profile(
                &["--profile=0", "--profile=3"],
                [running(&["VRChat.exe", "--profile=3"])]
            ),
            LaunchProfileCheck::AlreadyRunning { profile: 3 }
        );
    }

    #[test]
    fn unreadable_or_unparseable_profiles_make_the_check_unknown() {
        assert_eq!(
            resolve_launch_profile(&["--profile=2"], [running(&["VRChat.exe"]), None]),
            LaunchProfileCheck::Unknown
        );
        assert_eq!(
            resolve_launch_profile(&["--profile=2"], [running(&["VRChat.exe", "--profile=x"])]),
            LaunchProfileCheck::Unknown
        );
        assert_eq!(
            resolve_launch_profile(&["--profile=x"], [running(&["VRChat.exe"])]),
            LaunchProfileCheck::Unknown
        );
        assert_eq!(
            resolve_launch_profile(&["--profile=x"], []),
            LaunchProfileCheck::Available
        );
    }

    #[test]
    fn a_known_conflict_wins_over_an_unreadable_process() {
        assert_eq!(
            resolve_launch_profile(&["--profile=1"], [None, running(&["--profile=1"])]),
            LaunchProfileCheck::AlreadyRunning { profile: 1 }
        );
    }

    #[test]
    fn proc_command_line_accepts_split_and_joined_proton_arguments() {
        assert_eq!(
            proc_command_line_tokens(b"Z:\\VRChat\\VRChat.exe\0--no-vr\0--profile=2\0"),
            ["Z:\\VRChat\\VRChat.exe", "--no-vr", "--profile=2"]
        );
        assert_eq!(
            proc_command_line_tokens(b"\"Z:\\Program Files\\VRChat.exe\" --profile=2\0"),
            ["\"Z:\\Program Files\\VRChat.exe\"", "--profile=2"]
        );
    }

    #[test]
    fn relaunch_arguments_keep_only_arguments_the_launcher_can_pass_back() {
        let command_line = r#""C:\Program Files (x86)\Steam\steamapps\common\VRChat\VRChat.exe" "vrchat://launch?id=wrld_1:2" --no-vr --profile=1 --startup-begin-ts=123 --custom="a b""#;

        assert_eq!(relaunch_arguments(command_line), "--no-vr --profile=1");
    }

    #[test]
    fn relaunch_arguments_from_tokens_drop_a_single_argument_that_contains_spaces() {
        let tokens = [
            "/opt/game/start_protected_game.exe",
            "--custom=a b",
            "--no-vr",
            "--profile=1",
        ];

        assert_eq!(
            relaunch_arguments_from_tokens(tokens),
            "--no-vr --profile=1"
        );
    }

    #[cfg(target_os = "linux")]
    const STEAMVR_PROCESS_FIXTURE: &str = "vrmonitor";

    #[cfg(not(target_os = "linux"))]
    const STEAMVR_PROCESS_FIXTURE: &str = "vrserver.exe";

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_vrchat_process_name_matches_vue_electron_host() {
        assert!(is_vrchat_process_name("VRChat.exe"));
        assert!(!is_vrchat_process_name("VRChat"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_steamvr_process_name_matches_vue_electron_host() {
        assert!(is_steamvr_process_name("vrmonitor"));
        assert!(is_steamvr_process_name("vrserver"));
        assert!(is_steamvr_process_name("VRServer.exe"));
        assert!(is_steamvr_process_name("vrcompositor"));
        assert!(is_steamvr_process_name("monado-service"));
        assert!(is_steamvr_process_name("WiVRn-wivrn-server"));
    }

    #[test]
    #[cfg(not(target_os = "linux"))]
    fn non_linux_vrchat_process_name_matches_game_process_only() {
        assert!(is_vrchat_process_name("VRChat.exe"));
        assert!(is_vrchat_process_name("vrchat.exe"));
        assert!(is_vrchat_process_name("VRChat"));
        assert!(!is_vrchat_process_name("VRChatHelper.exe"));
        assert!(is_steamvr_process_name("vrserver"));
        assert!(is_steamvr_process_name("vrserver.exe"));
        assert!(is_steamvr_process_name("VRServer.exe"));
    }

    #[test]
    fn detects_combined_status_from_process_names() {
        let status = detect_process_status_from_names(["VRChat.exe", STEAMVR_PROCESS_FIXTURE]);
        assert!(status.is_game_running);
        assert!(status.is_steamvr_running);
    }

    #[test]
    fn initial_discovery_tracks_targets_started_before_app() {
        let game_pid = Pid::from_u32(10);
        let steamvr_pid = Pid::from_u32(20);
        let mut cache = ProcessHandleCache::default();

        let cached_status = cache.retain_running(|_: &u32| true);
        assert!(!cached_status.is_game_running);
        assert!(!cached_status.is_steamvr_running);

        let status = cache.update_from_processes(
            [
                (game_pid, "VRChat.exe"),
                (steamvr_pid, STEAMVR_PROCESS_FIXTURE),
            ],
            |pid| Some(pid.as_u32()),
        );

        assert!(status.is_game_running);
        assert!(status.is_steamvr_running);
        assert_eq!(cache.game, Some(game_pid.as_u32()));
        assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
    }

    #[test]
    fn missing_target_keeps_discovery_enabled_until_it_starts() {
        let game_pid = Pid::from_u32(10);
        let steamvr_pid = Pid::from_u32(20);
        let mut cache = ProcessHandleCache::default();

        let initial =
            cache.update_from_processes([(game_pid, "VRChat.exe")], |pid| Some(pid.as_u32()));
        assert!(initial.is_game_running);
        assert!(!initial.is_steamvr_running);

        let cached_status = cache.retain_running(|_: &u32| true);
        assert!(cached_status.is_game_running);
        assert!(!cached_status.is_steamvr_running);

        let status = cache.update_from_processes([(steamvr_pid, STEAMVR_PROCESS_FIXTURE)], |pid| {
            Some(pid.as_u32())
        });

        assert!(status.is_game_running);
        assert!(status.is_steamvr_running);
        assert_eq!(cache.game, Some(game_pid.as_u32()));
        assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
    }

    #[test]
    fn exited_target_is_rediscovered_in_the_same_poll() {
        let old_game_pid = Pid::from_u32(10);
        let new_game_pid = Pid::from_u32(11);
        let steamvr_pid = Pid::from_u32(20);
        let mut cache = ProcessHandleCache {
            game: Some(old_game_pid.as_u32()),
            steamvr: Some(steamvr_pid.as_u32()),
        };

        let cached_status = cache.retain_running(|pid| *pid != old_game_pid.as_u32());
        assert!(!cached_status.is_game_running);
        assert!(cached_status.is_steamvr_running);

        let status =
            cache.update_from_processes([(new_game_pid, "VRChat.exe")], |pid| Some(pid.as_u32()));

        assert!(status.is_game_running);
        assert!(status.is_steamvr_running);
        assert_eq!(cache.game, Some(new_game_pid.as_u32()));
        assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
    }

    #[test]
    fn failed_handle_open_preserves_snapshot_status_without_caching() {
        let game_pid = Pid::from_u32(10);
        let steamvr_pid = Pid::from_u32(20);
        let mut cache = ProcessHandleCache::<u32>::default();

        let status = cache.update_from_processes(
            [
                (game_pid, "VRChat.exe"),
                (steamvr_pid, STEAMVR_PROCESS_FIXTURE),
            ],
            |_| None,
        );

        assert!(status.is_game_running);
        assert!(status.is_steamvr_running);
        assert!(cache.game.is_none());
        assert!(cache.steamvr.is_none());

        let cached_status = cache.retain_running(|_| true);
        assert!(!cached_status.is_game_running);
        assert!(!cached_status.is_steamvr_running);
    }

    #[test]
    #[cfg(windows)]
    fn windows_process_handle_detects_current_process() {
        let handle = super::WindowsProcessHandle::open(Pid::from_u32(std::process::id())).unwrap();
        assert!(handle.is_running());
    }

    #[test]
    #[cfg(windows)]
    fn windows_process_handle_detects_process_exit() {
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "ping.exe -n 2 127.0.0.1 >NUL"])
            .spawn()
            .unwrap();
        let handle = super::WindowsProcessHandle::open(Pid::from_u32(child.id())).unwrap();

        assert!(handle.is_running());
        assert!(child.wait().unwrap().success());
        assert!(!handle.is_running());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_detector_does_not_keep_proc_stat_files_open() {
        let mut detector = super::ProcessStatusDetector::new();
        detector.detect();
        let stat_fds = std::fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
            .filter(|target| {
                target.starts_with("/proc") && target.file_name().is_some_and(|name| name == "stat")
            })
            .count();
        assert_eq!(stat_fds, 0);
    }

    #[test]
    fn legacy_vrcx_process_name_does_not_match_vrcx_zero() {
        assert!(is_legacy_vrcx_process_name("VRCX.exe"));
        assert!(is_legacy_vrcx_process_name("vrcx"));
        assert!(!is_legacy_vrcx_process_name("VRCX-0.exe"));
    }

    #[test]
    fn linux_launch_prefers_the_vrchat_proton_process() {
        let selected =
            select_linux_vrchat_process_id(vec![10, 20], |process_id| match process_id {
                10 => Some(b"WINEPREFIX=/games/compatdata/123/pfx\0".to_vec()),
                20 => Some(b"WINEPREFIX=/games/compatdata/438100/pfx\0".to_vec()),
                _ => None,
            });

        assert_eq!(selected, Some(20));
    }

    #[test]
    fn linux_launch_falls_back_to_the_first_vrchat_process() {
        let selected = select_linux_vrchat_process_id(vec![10, 20], |_| None);

        assert_eq!(selected, Some(10));
    }

    #[test]
    fn macos_obelisk_detects_vrchat_wsd_and_steam_host_processes() {
        assert!(super::is_macos_obelisk_candidate("wsd"));
        assert!(super::is_macos_obelisk_candidate("obelisk-steam-host"));
        assert!(!super::is_macos_obelisk_candidate("Finder"));

        let wsd_exe = std::path::Path::new(
            "/var/folders/ql/x/T/obelisk-apps/VRChat/VRChat.app/Contents/MacOS/wsd",
        );
        assert!(super::is_macos_obelisk_vrchat_process(
            "wsd",
            Some(wsd_exe),
            &[]
        ));
        assert!(!super::is_macos_obelisk_vrchat_process(
            "wsd",
            Some(std::path::Path::new(
                "/tmp/obelisk-apps/Other/Other.app/Contents/MacOS/wsd"
            )),
            &[]
        ));
        assert!(super::is_macos_obelisk_vrchat_process(
            "obelisk-steam-host",
            None,
            &[
                "obelisk-steam-host".into(),
                "engine".into(),
                "steamclient.dylib".into(),
                "438100".into(),
            ]
        ));
        assert!(!super::is_macos_obelisk_vrchat_process(
            "obelisk-steam-host",
            None,
            &["obelisk-steam-host".into(), "supervise".into()]
        ));
    }

    #[test]
    fn macos_obelisk_extracts_supervisor_pid_and_vrchat_arguments() {
        assert_eq!(
            super::obelisk_supervisor_pid_from_wsd_cmd(&[
                "wsd".into(),
                "--dir".into(),
                "obelisk-engine-80390".into(),
            ]),
            Some(80390)
        );
        let tokens = super::extract_obelisk_vrchat_tokens(&[
            "/bin/bash".into(),
            "-c".into(),
            "...".into(),
            "--".into(),
            r"C:\windows\system32\steam.exe".into(),
            "/opt/game/start_protected_game.exe".into(),
            "--no-vr".into(),
            "--profile=1".into(),
        ])
        .unwrap();
        assert_eq!(
            tokens,
            [
                "/opt/game/start_protected_game.exe",
                "--no-vr",
                "--profile=1"
            ]
        );
    }
}
