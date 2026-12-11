use crate::prompt::{prompt_password, report_error};
use batshift_core::{
    inspect_payload_header, sanitize_relative_path, unpack_payload, BatShiftError, PayloadArchive,
    ScriptType, WorkingDirMode, PAYLOAD_RESOURCE_NAME,
};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, BOOL, ERROR_INSUFFICIENT_BUFFER, HANDLE, HLOCAL,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::Win32::System::Console::{
    SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT, CTRL_LOGOFF_EVENT,
    CTRL_SHUTDOWN_EVENT,
};
use windows::Win32::System::Environment::GetCommandLineW;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::LibraryLoader::{
    FindResourceW, GetModuleHandleW, LoadResource, LockResource, SizeofResource,
};
use windows::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, ResumeThread,
    TerminateProcess, WaitForSingleObject, CREATE_NO_WINDOW, CREATE_SUSPENDED, INFINITE,
    PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

struct CleanupState {
    temp_dir: Option<PathBuf>,
    job_handle: Option<isize>,
}

static CLEANUP_STATE: OnceLock<Mutex<CleanupState>> = OnceLock::new();

fn cleanup_state() -> &'static Mutex<CleanupState> {
    CLEANUP_STATE.get_or_init(|| {
        Mutex::new(CleanupState {
            temp_dir: None,
            job_handle: None,
        })
    })
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        remove_dir_with_retries(&self.0);
        if let Ok(mut st) = cleanup_state().lock() {
            st.temp_dir = None;
        }
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

fn remove_dir_with_retries(path: &Path) {
    for attempt in 0..8 {
        if !path.exists() {
            return;
        }
        if std::fs::remove_dir_all(path).is_ok() {
            return;
        }
        if attempt < 7 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    }
}

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    match ctrl_type {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => {
            // Let child handle Ctrl+C / Ctrl+Break and exit cleanly; TempDirGuard handles cleanup.
            BOOL(1)
        }
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => {
            if let Ok(mut st) = cleanup_state().lock() {
                if let Some(job_raw) = st.job_handle.take() {
                    let job = HANDLE(job_raw as *mut std::ffi::c_void);
                    let _ = TerminateJobObject(job, 1);
                    let _ = CloseHandle(job);
                }
                if let Some(dir) = st.temp_dir.take() {
                    remove_dir_with_retries(&dir);
                }
            }
            BOOL(0)
        }
        _ => BOOL(0),
    }
}

/// Entrypoint shared by both `batshift-stub-console` and `batshift-stub-gui`.
pub fn run_stub(is_gui: bool) -> ! {
    let code = match run_stub_inner(is_gui) {
        Ok(exit_code) => exit_code,
        Err(err) => {
            report_error(is_gui, "BatShift Runtime Error", &err);
            1
        }
    };
    std::process::exit(code);
}

fn run_stub_inner(is_gui: bool) -> Result<i32, String> {
    let _ = unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), true) };

    // 1. Load BATSHIFT_PAYLOAD from embedded PE RT_RCDATA resource
    let payload_bytes = load_embedded_payload()?;
    let header = inspect_payload_header(&payload_bytes).map_err(|e| e.to_string())?;

    // 2. Decrypt & decompress payload (prompting for password if required)
    let archive = unpack_with_optional_prompt(&payload_bytes, header.is_password_protected(), is_gui)?;

    // 3. Extract script & embedded files into restricted %TEMP%\batshift_<pid>_<random_hex>
    let temp_dir = create_restricted_temp_dir()?;
    if let Ok(mut st) = cleanup_state().lock() {
        st.temp_dir = Some(temp_dir.clone());
    }
    let _temp_guard = TempDirGuard(temp_dir.clone());

    let script_path = extract_archive(&temp_dir, &archive)?;

    // 4. Configure BATSHIFT_DIR and BATSHIFT_EXE env vars for the child process
    std::env::set_var("BATSHIFT_DIR", &temp_dir);
    let current_exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    std::env::set_var("BATSHIFT_EXE", &current_exe);

    // 5. Extract raw CLI arguments (preserving spaces, quotes, and cmd metacharacters)
    let raw_cmd = unsafe { GetCommandLineW().to_string() }.unwrap_or_default();
    let raw_args = extract_raw_args_tail(&raw_cmd);

    // 6. Build command line for script host
    let (exe_path, cmd_line) = build_host_command(&archive, &script_path, raw_args)?;

    let cwd_override = match archive.metadata.working_dir {
        WorkingDirMode::Caller => None,
        WorkingDirMode::TempDir => Some(temp_dir.as_path()),
    };

    // 7. Launch child inside a Kill-On-Close Job Object
    spawn_and_wait(&exe_path, &cmd_line, cwd_override, is_gui)
}

fn load_embedded_payload() -> Result<Vec<u8>, String> {
    unsafe {
        let hmodule = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        let res_name = HSTRING::from(PAYLOAD_RESOURCE_NAME);
        let rt_rcdata = PCWSTR(10usize as *const u16);
        let hrsrc = FindResourceW(hmodule, &res_name, rt_rcdata);
        if hrsrc.is_invalid() {
            return Err("No BATSHIFT_PAYLOAD resource found in executable.".to_string());
        }
        let hglobal =
            LoadResource(hmodule, hrsrc).map_err(|e| format!("LoadResource failed: {e}"))?;
        let ptr = LockResource(hglobal);
        if ptr.is_null() {
            return Err("LockResource returned null.".to_string());
        }
        let size = SizeofResource(hmodule, hrsrc) as usize;
        Ok(std::slice::from_raw_parts(ptr as *const u8, size).to_vec())
    }
}

fn unpack_with_optional_prompt(
    payload_bytes: &[u8],
    password_protected: bool,
    is_gui: bool,
) -> Result<PayloadArchive, String> {
    if !password_protected {
        let (_, archive) = unpack_payload(payload_bytes, None).map_err(|e| e.to_string())?;
        return Ok(archive);
    }

    for attempt in 0..3 {
        let pw = prompt_password(is_gui, "BatShift")
            .ok_or_else(|| "Password entry cancelled.".to_string())?;
        match unpack_payload(payload_bytes, Some(&pw)) {
            Ok((_, archive)) => return Ok(archive),
            Err(BatShiftError::Crypto) if attempt < 2 => {
                report_error(is_gui, "Invalid Password", "Incorrect password. Please try again.");
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Maximum password attempts exceeded.".to_string())
}

fn current_user_sid_string() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return None;
        }
        let _token_guard = HandleGuard(token);

        let mut needed: u32 = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 || GetLastError() != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }

        let mut buf = vec![0u8; needed as usize];
        if GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
            needed,
            &mut needed,
        )
        .is_err()
        {
            return None;
        }

        let token_user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut sid_wstr = PWSTR::null();
        if ConvertSidToStringSidW(token_user.User.Sid, &mut sid_wstr).is_err() {
            return None;
        }
        let sid_str = sid_wstr.to_string().ok();
        let _ = LocalFree(HLOCAL(sid_wstr.0 as *mut std::ffi::c_void));
        sid_str
    }
}

fn create_restricted_temp_dir() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    let rnd: u64 = rand::random();
    let dir = base.join(format!("batshift_{pid}_{rnd:016x}"));

    if let Some(sid) = current_user_sid_string() {
        let sddl = HSTRING::from(format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        let ok_sd = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &sddl,
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
        };
        if ok_sd.is_ok() {
            let sa = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: sd.0,
                bInheritHandle: BOOL(0),
            };
            let wide_dir = HSTRING::from(dir.as_os_str());
            let created = unsafe { CreateDirectoryW(&wide_dir, Some(&sa)) };
            let _ = unsafe { LocalFree(HLOCAL(sd.0)) };
            if created.is_ok() {
                return Ok(dir);
            }
        }
    }

    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;
    Ok(dir)
}

fn extract_archive(temp_dir: &Path, archive: &PayloadArchive) -> Result<PathBuf, String> {
    for asset in &archive.files {
        let rel = sanitize_relative_path(&asset.relative_path).map_err(|e| e.to_string())?;
        let dest = temp_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create asset dir: {e}"))?;
        }
        std::fs::write(&dest, &asset.data)
            .map_err(|e| format!("Failed to write embedded asset '{}': {e}", asset.relative_path))?;
    }

    let clean_script_name = Path::new(&archive.metadata.script_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("main.bat");
    let script_path = temp_dir.join(clean_script_name);

    let mut script_data = archive.script_bytes.as_slice();
    // Strip UTF-8 BOM if present, since cmd.exe fails on BOM bytes before @echo off.
    if script_data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        script_data = &script_data[3..];
    }

    if archive.metadata.script_type == ScriptType::Batch {
        let mut normalized = Vec::with_capacity(64 + script_data.len());
        if archive.metadata.utf8_mode {
            normalized.extend_from_slice(
                b"@if exist \"%SystemRoot%\\System32\\chcp.com\" \"%SystemRoot%\\System32\\chcp.com\" 65001 >nul 2>nul & verify >nul\r\n",
            );
        }
        let mut prev_cr = false;
        for &b in script_data {
            if b == b'\n' && !prev_cr {
                normalized.push(b'\r');
            }
            normalized.push(b);
            prev_cr = b == b'\r';
        }
        std::fs::write(&script_path, &normalized)
            .map_err(|e| format!("Failed to write script: {e}"))?;
    } else {
        std::fs::write(&script_path, script_data)
            .map_err(|e| format!("Failed to write script: {e}"))?;
    }

    Ok(script_path)
}

/// Strips argv[0] from the Windows command line, returning the exact raw argument tail.
pub fn extract_raw_args_tail(cmd_line: &str) -> &str {
    let bytes = cmd_line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if i >= bytes.len() {
        return "";
    }

    if bytes[i] == b'"' {
        i += 1;
        while i < bytes.len() && bytes[i] != b'"' {
            i += 1;
        }
        if i < bytes.len() {
            i += 1; // skip closing quote
        }
    } else {
        while i < bytes.len() && bytes[i] != b' ' && bytes[i] != b'\t' {
            i += 1;
        }
    }

    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    &cmd_line[i..]
}

fn resolve_system_exe(name: &str) -> PathBuf {
    if let Ok(sys_root) = std::env::var("SystemRoot") {
        let candidate = Path::new(&sys_root).join("System32").join(name);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(name)
}

fn resolve_powershell_exe(use_pwsh: bool) -> PathBuf {
    if use_pwsh {
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join("pwsh.exe");
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
        return PathBuf::from("pwsh.exe");
    }

    if let Ok(sys_root) = std::env::var("SystemRoot") {
        let ps = Path::new(&sys_root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if ps.is_file() {
            return ps;
        }
    }
    PathBuf::from("powershell.exe")
}

fn escape_unquoted_cmd_metachars(raw_args: &str) -> String {
    let mut out = String::with_capacity(raw_args.len());
    let mut in_quotes = false;
    for ch in raw_args.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                out.push('"');
            }
            '&' | '|' | '<' | '>' | '(' | ')' if !in_quotes => {
                out.push('^');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn build_host_command(
    archive: &PayloadArchive,
    script_path: &Path,
    raw_args: &str,
) -> Result<(PathBuf, String), String> {
    let script_str = script_path.to_string_lossy();
    match archive.metadata.script_type {
        ScriptType::Batch => {
            let cmd_exe = resolve_system_exe("cmd.exe");
            // `/d /s /c` guarantees cmd strips only the outermost pair of quotes,
            // preserving any quotes, spaces, and special chars inside raw_args.
            let safe_args = escape_unquoted_cmd_metachars(raw_args);
            let inner = if safe_args.is_empty() {
                format!("\"{script_str}\"")
            } else {
                format!("\"{script_str}\" {safe_args}")
            };
            let cmd_line = format!("\"{}\" /d /s /c \"{inner}\"", cmd_exe.to_string_lossy());
            Ok((cmd_exe, cmd_line))
        }
        ScriptType::PowerShell => {
            let ps_exe = resolve_powershell_exe(archive.metadata.pwsh);
            let cmd_line = if raw_args.is_empty() {
                format!(
                    "\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{script_str}\"",
                    ps_exe.to_string_lossy()
                )
            } else {
                format!(
                    "\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{script_str}\" {raw_args}",
                    ps_exe.to_string_lossy()
                )
            };
            Ok((ps_exe, cmd_line))
        }
    }
}

fn spawn_and_wait(
    exe_path: &Path,
    cmd_line: &str,
    cwd: Option<&Path>,
    is_gui: bool,
) -> Result<i32, String> {
    unsafe {
        let job = CreateJobObjectW(None, None).map_err(|e| format!("CreateJobObjectW failed: {e}"))?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .map_err(|e| {
            let _ = CloseHandle(job);
            format!("SetInformationJobObject failed: {e}")
        })?;

        if let Ok(mut st) = cleanup_state().lock() {
            st.job_handle = Some(job.0 as isize);
        }
        let _job_guard = HandleGuard(job);

        let app_wide = HSTRING::from(exe_path.as_os_str());
        let mut cmd_wide: Vec<u16> = cmd_line.encode_utf16().chain(std::iter::once(0)).collect();
        let cwd_wide = cwd.map(|p| HSTRING::from(p.as_os_str()));

        let mut si = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut creation_flags = CREATE_SUSPENDED;
        if is_gui {
            creation_flags |= CREATE_NO_WINDOW;
            si.dwFlags |= STARTF_USESHOWWINDOW;
            si.wShowWindow = SW_HIDE.0 as u16;
        }

        let mut pi = PROCESS_INFORMATION::default();
        CreateProcessW(
            &app_wide,
            PWSTR(cmd_wide.as_mut_ptr()),
            None,
            None,
            !is_gui,
            creation_flags,
            None,
            cwd_wide.as_ref().map(|h| PCWSTR(h.as_ptr())).unwrap_or(PCWSTR::null()),
            &si,
            &mut pi,
        )
        .map_err(|e| format!("CreateProcessW failed: {e}"))?;

        let _proc_guard = HandleGuard(pi.hProcess);
        let _thread_guard = HandleGuard(pi.hThread);

        if let Err(e) = AssignProcessToJobObject(job, pi.hProcess) {
            let _ = TerminateProcess(pi.hProcess, 1);
            return Err(format!("AssignProcessToJobObject failed: {e}"));
        }

        if ResumeThread(pi.hThread) == u32::MAX {
            let _ = TerminateProcess(pi.hProcess, 1);
            return Err("ResumeThread failed".to_string());
        }

        WaitForSingleObject(pi.hProcess, INFINITE);

        let mut exit_code: u32 = 1;
        GetExitCodeProcess(pi.hProcess, &mut exit_code)
            .map_err(|e| format!("GetExitCodeProcess failed: {e}"))?;

        if let Ok(mut st) = cleanup_state().lock() {
            st.job_handle = None;
        }

        Ok(exit_code as i32)
    }
}
