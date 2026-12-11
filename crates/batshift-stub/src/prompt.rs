use std::io::{self, BufRead, Write};
use std::sync::Mutex;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT};
use windows::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, SetConsoleMode, CONSOLE_MODE, ENABLE_ECHO_INPUT,
    STD_INPUT_HANDLE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, MessageBoxW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetWindowLongPtrW, ShowWindow, TranslateMessage, BM_CLICK,
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CREATESTRUCTW, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA,
    HMENU, MB_ICONERROR, MB_OK, MSG, SW_SHOW, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_KEYDOWN, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE,
};

pub fn report_error(is_gui: bool, title: &str, msg: &str) {
    if is_gui {
        let wide_title = HSTRING::from(title);
        let wide_msg = HSTRING::from(msg);
        unsafe {
            MessageBoxW(HWND::default(), &wide_msg, &wide_title, MB_OK | MB_ICONERROR);
        }
    } else {
        eprintln!("[BatShift Error] {msg}");
    }
}

pub fn prompt_password(is_gui: bool, app_name: &str) -> Option<String> {
    if is_gui {
        prompt_password_gui(app_name)
    } else {
        prompt_password_console(app_name)
    }
}

fn prompt_password_console(app_name: &str) -> Option<String> {
    eprint!("Enter password to unlock '{app_name}': ");
    let _ = io::stderr().flush();

    let stdin_handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) }.ok();
    let mut old_mode = CONSOLE_MODE(0);
    let mut echo_disabled = false;

    if let Some(h) = stdin_handle {
        if unsafe { GetConsoleMode(h, &mut old_mode) }.is_ok() {
            let new_mode = CONSOLE_MODE(old_mode.0 & !ENABLE_ECHO_INPUT.0);
            if unsafe { SetConsoleMode(h, new_mode) }.is_ok() {
                echo_disabled = true;
            }
        }
    }

    let mut line = String::new();
    let read_res = io::stdin().lock().read_line(&mut line);

    if echo_disabled {
        if let Some(h) = stdin_handle {
            let _ = unsafe { SetConsoleMode(h, old_mode) };
        }
        eprintln!();
    }

    match read_res {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_string()),
    }
}

struct DialogState {
    edit_hwnd: HWND,
    ok_hwnd: HWND,
    submitted: bool,
    password: String,
}

static DIALOG_LOCK: Mutex<()> = Mutex::new(());

fn prompt_password_gui(app_name: &str) -> Option<String> {
    let _guard = DIALOG_LOCK.lock().ok()?;
    let hmodule = unsafe { GetModuleHandleW(None) }.ok()?;
    let hinstance: HINSTANCE = hmodule.into();
    let class_name = w!("BatShiftPasswordDialog");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(password_wnd_proc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe { RegisterClassW(&wc) };

    let mut state = Box::new(DialogState {
        edit_hwnd: HWND::default(),
        ok_hwnd: HWND::default(),
        submitted: false,
        password: String::new(),
    });
    let state_ptr = &mut *state as *mut DialogState;

    let title = HSTRING::from(format!("{app_name} — Password Required"));
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            &title,
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            400,
            300,
            380,
            165,
            HWND::default(),
            HMENU::default(),
            hinstance,
            Some(state_ptr as *const std::ffi::c_void),
        )
    }
    .ok()?;

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN && msg.wParam.0 == 0x0D {
                let _ = SendMessageW(state.ok_hwnd, BM_CLICK, WPARAM(0), LPARAM(0));
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if state.submitted {
        Some(state.password.clone())
    } else {
        None
    }
}

const ID_EDIT: isize = 101;
const ID_OK: isize = 102;
const ID_CANCEL: isize = 103;

unsafe extern "system" fn password_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            let state_ptr = cs.lpCreateParams as *mut DialogState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

            let font = GetStockObject(DEFAULT_GUI_FONT);
            let hinst = cs.hInstance;

            let label = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Enter password to unlock executable:"),
                WS_CHILD | WS_VISIBLE,
                16,
                14,
                330,
                20,
                hwnd,
                HMENU::default(),
                hinst,
                None,
            )
            .unwrap_or_default();

            let edit = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                PCWSTR::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | WS_TABSTOP
                    | WINDOW_STYLE(ES_PASSWORD as u32)
                    | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                16,
                40,
                330,
                24,
                hwnd,
                HMENU(ID_EDIT as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();

            let ok_btn = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Unlock"),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                176,
                80,
                80,
                28,
                hwnd,
                HMENU(ID_OK as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();

            let cancel_btn = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Cancel"),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                266,
                80,
                80,
                28,
                hwnd,
                HMENU(ID_CANCEL as *mut _),
                hinst,
                None,
            )
            .unwrap_or_default();

            for ctrl in [label, edit, ok_btn, cancel_btn] {
                SendMessageW(ctrl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            }

            if !state_ptr.is_null() {
                (*state_ptr).edit_hwnd = edit;
                (*state_ptr).ok_hwnd = ok_btn;
            }
            let _ = SetFocus(edit);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as isize;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DialogState;
            if id == ID_OK && !ptr.is_null() {
                let edit = (*ptr).edit_hwnd;
                let len = GetWindowTextLengthW(edit);
                let mut buf = vec![0u16; (len as usize) + 1];
                let copied = GetWindowTextW(edit, &mut buf);
                (*ptr).password = String::from_utf16_lossy(&buf[..copied as usize]);
                (*ptr).submitted = true;
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
                return LRESULT(0);
            } else if id == ID_CANCEL {
                let _ = DestroyWindow(hwnd);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
