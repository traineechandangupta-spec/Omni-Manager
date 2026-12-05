//! Windows shell for Omni Manager: a system-tray icon that is always
//! accessible plus a dashboard window with total and per-core CPU usage.
//!
//! Win32 is accessed through the official `windows` crate; no other language
//! or framework is involved.

#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DrawTextW, EndPaint, GetStockObject, InvalidateRect,
    SelectObject, SetBkMode, SetTextColor, DEFAULT_GUI_FONT, DT_LEFT, DT_SINGLELINE, DT_TOP, HDC,
    PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::sampler::{bar, truncate_label, CpuSampler, Sample};

const TRAY_ID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const TIMER_ID: usize = 1;
const TIMER_PERIOD_MS: u32 = 1000;
const ID_SHOW: usize = 2001;
const ID_PAUSE: usize = 2002;
const ID_EXIT: usize = 2003;
const MAX_CORE_ROWS: usize = 16;

// All Win32 interaction happens on the single message-loop thread, so
// thread-local storage is enough (avoids Send/Sync bounds on HWND handles).
thread_local! {
    static MAIN_HWND: Cell<usize> = const { Cell::new(0) };
    static SAMPLER: RefCell<Option<CpuSampler>> = const { RefCell::new(None) };
    static LATEST: RefCell<Option<Sample>> = const { RefCell::new(None) };
}

static PAUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn hwnd_addr(h: HWND) -> usize {
    h.0 as usize
}

fn hwnd_from(a: usize) -> HWND {
    HWND(a as *mut c_void)
}

/// Entry point: register the window class, create the dashboard window (kept
/// hidden), install the tray icon, then run the message loop.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let hinstance = {
            let m = GetModuleHandleW(None)?;
            HINSTANCE(m.0)
        };

        let class_name = HSTRING::from("OmniManagerWndClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(None, IDI_APPLICATION)?,
            hbrBackground: CreateSolidBrush(COLORREF(0x0022_1E1E)),
            lpszClassName: PCWSTR::from_raw(class_name.as_ptr()),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("RegisterClassW failed".into());
        }

        let title = HSTRING::from("Omni Manager");
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR::from_raw(class_name.as_ptr()),
            PCWSTR::from_raw(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            520,
            720,
            None,
            None,
            hinstance,
            None,
        )?;

        MAIN_HWND.with(|c| c.set(hwnd_addr(hwnd)));
        SAMPLER.with(|s| *s.borrow_mut() = Some(CpuSampler::new()));

        add_tray_icon(hwnd)?;
        on_tick();

        // Returns the timer id (0 on failure); the WM_TIMER handler drives sampling.
        SetTimer(hwnd, TIMER_ID, TIMER_PERIOD_MS, None);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let mouse = lparam.0 as u32;
            if mouse == WM_LBUTTONUP {
                toggle_dashboard(hwnd);
            } else if mouse == WM_RBUTTONUP {
                show_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            match id {
                ID_SHOW => toggle_dashboard(hwnd),
                ID_PAUSE => {
                    let now = !PAUSED.load(std::sync::atomic::Ordering::SeqCst);
                    PAUSED.store(now, std::sync::atomic::Ordering::SeqCst);
                    on_tick();
                }
                ID_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            on_tick();
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            // Hide instead of quitting: the app stays accessible in the tray.
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray_icon();
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn toggle_dashboard(hwnd: HWND) {
    unsafe {
        if IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_HIDE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let s_show = HSTRING::from("Show / hide dashboard");
        let s_pause = HSTRING::from("Pause monitoring");
        let s_exit = HSTRING::from("Exit");
        let _ = AppendMenuW(menu, MF_STRING, ID_SHOW, PCWSTR::from_raw(s_show.as_ptr()));
        let flags = if PAUSED.load(std::sync::atomic::Ordering::SeqCst) {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, flags, ID_PAUSE, PCWSTR::from_raw(s_pause.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_EXIT, PCWSTR::from_raw(s_exit.as_ptr()));
        let _ = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    }
}

fn on_tick() {
    let paused = PAUSED.load(std::sync::atomic::Ordering::SeqCst);
    let sample = SAMPLER.with(|s| match s.borrow_mut().as_mut() {
        Some(sampler) => Some(sampler.sample(paused)),
        None => None,
    });
    let Some(sample) = sample else { return };
    LATEST.with(|l| *l.borrow_mut() = Some(sample.clone()));
    update_tooltip(&sample);
    unsafe {
        let addr = MAIN_HWND.with(|c| c.get());
        if addr != 0 {
            let _ = InvalidateRect(hwnd_from(addr), None, true);
        }
    }
}

fn add_tray_icon(hwnd: HWND) -> Result<(), Box<dyn std::error::Error>> {
    let icon = unsafe { LoadIconW(None, IDI_APPLICATION)? };
    let mut nid = NOTIFYICONDATAW::default();
    nid.hWnd = hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;
    set_tip(&mut nid.szTip, "Omni Manager - starting...");
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    if !added.as_bool() {
        return Err("Shell_NotifyIconW(NIM_ADD) failed".into());
    }
    Ok(())
}

fn update_tooltip(sample: &Sample) {
    let addr = MAIN_HWND.with(|c| c.get());
    if addr == 0 {
        return;
    }
    let paused = PAUSED.load(std::sync::atomic::Ordering::SeqCst);
    let tip = if paused {
        format!("Omni Manager - CPU paused ({:.1}% last seen)", sample.total)
    } else {
        format!("Omni Manager - CPU {:.1}%", sample.total)
    };
    let mut nid = NOTIFYICONDATAW::default();
    nid.hWnd = hwnd_from(addr);
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_TIP;
    set_tip(&mut nid.szTip, &tip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon() {
    let addr = MAIN_HWND.with(|c| c.get());
    if addr == 0 {
        return;
    }
    let mut nid = NOTIFYICONDATAW::default();
    nid.hWnd = hwnd_from(addr);
    nid.uID = TRAY_ID;
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn set_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.truncate(127);
    buf[..wide.len()].copy_from_slice(&wide);
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.0.is_null() {
            return;
        }
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);

        let stock = GetStockObject(DEFAULT_GUI_FONT);
        let old = SelectObject(hdc, stock);
        let _ = SetBkMode(hdc, TRANSPARENT);

        let mut y = 22;
        draw_line(
            hdc,
            rc.right,
            &mut y,
            "OMNI MANAGER - CPUI",
            COLORREF(0x00B0C94E),
            34,
        );
        y += 12;

        let sample = LATEST.with(|l| l.borrow().clone());
        match &sample {
            Some(s) => {
                let label = format!("{:<8} {} {:5.1} %", "TOTAL", bar(s.total, 20), s.total);
                draw_line(hdc, rc.right, &mut y, &label, usage_color(s.total), 32);
                y += 16;

                let shown = s.cores.len().min(MAX_CORE_ROWS);
                for core in &s.cores[..shown] {
                    let line = format!(
                        "{:<8} {} {:5.1} %",
                        truncate_label(&core.name, 8),
                        bar(core.usage, 20),
                        core.usage
                    );
                    draw_line(hdc, rc.right, &mut y, &line, usage_color(core.usage), 30);
                }
                if s.cores.len() > shown {
                    let more = format!("+ {} more logical cores", s.cores.len() - shown);
                    draw_line(hdc, rc.right, &mut y, &more, COLORREF(0x00808080), 30);
                }
            }
            None => {
                draw_line(
                    hdc,
                    rc.right,
                    &mut y,
                    "Waiting for the first sample...",
                    COLORREF(0x00D4D4D4),
                    30,
                );
            }
        }

        y += 20;
        draw_line(
            hdc,
            rc.right,
            &mut y,
            "Tray: left-click = dashboard, right-click = menu",
            COLORREF(0x00808080),
            30,
        );

        let _ = SelectObject(hdc, old);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn draw_line(hdc: HDC, right: i32, y: &mut i32, text: &str, color: COLORREF, height: i32) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut line = RECT {
        left: 28,
        top: *y,
        right: right - 28,
        bottom: *y + height,
    };
    unsafe {
        let _ = SetTextColor(hdc, color);
        let _ = DrawTextW(hdc, &mut wide, &mut line, DT_LEFT | DT_SINGLELINE | DT_TOP);
    }
    *y += height + 6;
}

fn usage_color(pct: f32) -> COLORREF {
    // COLORREF layout is 0x00BBGGRR.
    if pct < 50.0 {
        COLORREF(0x004EC94E) // green
    } else if pct < 80.0 {
        COLORREF(0x007BC0E5) // amber
    } else {
        COLORREF(0x004C4CF1) // red
    }
}
