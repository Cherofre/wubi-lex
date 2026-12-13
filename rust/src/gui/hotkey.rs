//! A session-only Windows shortcut. The worker owns the shortcut, window,
//! input buffer and message queue. No hooks or input from other windows.
use std::{
    cell::Cell,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{
            HiDpi::GetDpiForWindow,
            Input::{Ime::ImmDisableIME, KeyboardAndMouse::*},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
use wubilex_rust::direct::{Action, Input};

const HOTKEY_ID: i32 = 1;
const INACTIVITY: usize = 1;
const TIMEOUT_MS: u32 = 12000;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    #[default]
    ControlAltO,
    ControlShiftF9,
    AltF8,
}
impl Shortcut {
    const ALL: [Self; 3] = [Self::ControlAltO, Self::ControlShiftF9, Self::AltF8];
    fn label(self) -> &'static str {
        match self {
            Self::ControlAltO => "Ctrl + Alt + O",
            Self::ControlShiftF9 => "Ctrl + Shift + F9",
            Self::AltF8 => "Alt + F8",
        }
    }
    fn keys(self) -> (u32, u16) {
        match self {
            Self::ControlAltO => (MOD_CONTROL | MOD_ALT, VK_O),
            Self::ControlShiftF9 => (MOD_CONTROL | MOD_SHIFT, VK_F9),
            Self::AltF8 => (MOD_ALT, VK_F8),
        }
    }
}

struct Listener {
    thread_id: u32,
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    events: Receiver<io::Result<Action>>,
}
impl Listener {
    fn start(shortcut: Shortcut) -> io::Result<Self> {
        Self::register(shortcut.keys())
    }
    fn register(keys: (u32, u16)) -> io::Result<Self> {
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        // Only status notifications cross threads. Keep them bounded while
        // the manager is minimized or busy with a workspace job.
        let (tx, events) = mpsc::sync_channel(8);
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let worker = thread::Builder::new()
            .name("wubi-direct".into())
            .spawn(move || {
                // SAFETY: the registration is scoped to this thread's message queue.
                let id = unsafe { GetCurrentThreadId() };
                if unsafe {
                    RegisterHotKey(null_mut(), HOTKEY_ID, keys.0 | MOD_NOREPEAT, keys.1.into())
                } == 0
                {
                    let _ = ready_tx.send(Err(io::Error::last_os_error()));
                    return;
                }
                let _registration = Registration;
                let popup = match Popup::new(id) {
                    Ok(window) => window,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                if ready_tx.send(Ok(id)).is_ok() {
                    popup.run(&tx, &stop, Action::launch);
                }
            })?;
        let thread_id = ready_rx
            .recv()
            .map_err(|_| io::Error::other("直通线程未能初始化"))??;
        Ok(Self {
            thread_id,
            stopped,
            worker: Some(worker),
            events,
        })
    }
    fn ended(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            // SAFETY: the worker creates its queue before reporting success.
            if worker.is_finished()
                || unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0
            {
                let _ = worker.join();
            }
        }
    }
}
struct Registration;
impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: registration and teardown happen on the same thread.
        unsafe {
            UnregisterHotKey(null_mut(), HOTKEY_ID);
        }
    }
}

thread_local! {static INPUT:Cell<Input>=Cell::new(Input::default());}

struct Popup {
    #[cfg(test)]
    isolated_desktop: bool,
    hwnd: HWND,
    class: Vec<u16>,
}
impl Popup {
    fn new(id: u32) -> io::Result<Self> {
        let class: Vec<u16> = format!("WubiLex.Direct.{id}\0").encode_utf16().collect();
        // SAFETY: only this new GUI thread's IME is disabled. All class data
        // remains valid through CreateWindowExW, and no app pointers escape.
        unsafe {
            if ImmDisableIME(id) == 0 {
                return Err(io::Error::other("无法为独立直通窗口关闭输入法"));
            }
            let instance = GetModuleHandleW(null());
            if instance.is_null() {
                return Err(io::Error::last_os_error());
            }
            let wc = WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(io::Error::last_os_error());
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class.as_ptr(),
                w!("WubiLex 直通"),
                WS_POPUP | WS_BORDER,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                let err = io::Error::last_os_error();
                UnregisterClassW(class.as_ptr(), instance);
                return Err(err);
            }
            Ok(Self {
                hwnd,
                class,
                #[cfg(test)]
                isolated_desktop: false,
            })
        }
    }

    fn focused(&self) -> bool {
        // SAFETY: only compare handles on this popup's own UI thread.
        unsafe {
            if GetFocus() != self.hwnd || IsWindowVisible(self.hwnd) == 0 {
                return false;
            }
            // An inactive desktop has no global foreground window. Only
            // the test harness can substitute its thread-local active window.
            #[cfg(test)]
            if self.isolated_desktop {
                return GetActiveWindow() == self.hwnd;
            }
            GetForegroundWindow() == self.hwnd
        }
    }
    fn toggle(&self) -> io::Result<()> {
        let hwnd = self.hwnd;
        // SAFETY: this window and all temporary Win32 structures belong to this thread.
        unsafe {
            if IsWindowVisible(hwnd) != 0 {
                dismiss(hwnd);
                return Ok(());
            }
            let target = GetForegroundWindow();
            let monitor = MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return Err(io::Error::last_os_error());
            }
            let area = info.rcWork;
            let dpi = GetDpiForWindow(target).max(96) as i32;
            let width = (470 * dpi / 96).min(area.right - area.left);
            let height = (158 * dpi / 96).min(area.bottom - area.top);
            let x = area.left + (area.right - area.left - width) / 2;
            let y = area.top + (area.bottom - area.top - height) / 3;
            INPUT.set(Input::default());
            if SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW) == 0 {
                return Err(io::Error::last_os_error());
            }
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            if !self.focused() {
                dismiss(hwnd);
                return Err(io::Error::other("直通窗口未取得焦点，此次已取消"));
            }
            self.refresh()
        }
    }
    fn refresh(&self) -> io::Result<()> {
        // SAFETY: the timer is local to our popup, with no callback pointer.
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
            if SetTimer(self.hwnd, INACTIVITY, TIMEOUT_MS, None) == 0 {
                dismiss(self.hwnd);
                return Err(io::Error::other("无法设置直通超时，已取消"));
            }
        }
        Ok(())
    }
    fn run(
        &self,
        tx: &SyncSender<io::Result<Action>>,
        stop: &AtomicBool,
        launch: impl Fn(Action) -> io::Result<()>,
    ) {
        let mut msg = MSG::default();
        // SAFETY: only dispatch messages delivered to this thread's own queue.
        loop {
            let status = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if stop.load(Ordering::Acquire) {
                break;
            }
            if status <= 0 {
                if status < 0 {
                    let _ = tx.try_send(Err(io::Error::last_os_error()));
                }
                break;
            }
            if msg.message == WM_HOTKEY && msg.wParam == HOTKEY_ID as usize {
                if let Err(e) = self.toggle() {
                    let _ = tx.try_send(Err(e));
                }
            } else if msg.hwnd == self.hwnd && msg.message == WM_KEYDOWN {
                // Ignore repeats (including a held activation shortcut) and
                // stale messages after a focus change.
                if msg.lParam & (1 << 30) != 0 || !self.focused() {
                    continue;
                }
                // Only unmodified letters, Backspace, Space and Enter are
                // commands. A shortcut such as Ctrl+Space cannot confirm.
                let vk = msg.wParam as u16;
                if vk != VK_ESCAPE
                    && [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                        .iter()
                        .any(|k| unsafe { GetKeyState(*k as i32) < 0 })
                {
                    continue;
                }
                let mut input = INPUT.get();
                let outcome = key(&mut input, vk);
                INPUT.set(input);
                match outcome {
                    Outcome::Show => {
                        if let Err(e) = self.refresh() {
                            let _ = tx.try_send(Err(e));
                        }
                    }
                    Outcome::Cancel => dismiss(self.hwnd),
                    Outcome::Open(a) => {
                        let result = launch(a).map(|()| a);
                        dismiss(self.hwnd);
                        let _ = tx.try_send(result);
                    }
                }
            } else {
                unsafe {
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}
impl Drop for Popup {
    fn drop(&mut self) {
        // SAFETY: created on this thread with this class and module.
        unsafe {
            DestroyWindow(self.hwnd);
            UnregisterClassW(self.class.as_ptr(), GetModuleHandleW(null()));
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
enum Outcome {
    Show,
    Cancel,
    Open(Action),
}
fn key(input: &mut Input, vk: u16) -> Outcome {
    match vk {
        VK_ESCAPE => {
            input.clear();
            return Outcome::Cancel;
        }
        VK_BACK => input.backspace(),
        VK_SPACE | VK_RETURN => {
            if let Some(a) = input.confirm() {
                return Outcome::Open(a);
            }
        }
        VK_SHIFT | VK_CONTROL | VK_MENU => {}
        VK_A..=VK_Z => input.letter(vk as u8),
        _ => input.letter(0),
    }
    Outcome::Show
}
fn dismiss(hwnd: HWND) {
    INPUT.set(Input::default());
    // SAFETY: only called with our own popup, on its GUI thread.
    unsafe {
        KillTimer(hwnd, INACTIVITY);
        if IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize => dismiss(hwnd),
        WM_TIMER if wp == INACTIVITY => dismiss(hwnd),
        WM_CLOSE | WM_KILLFOCUS => dismiss(hwnd),
        WM_PAINT => paint(hwnd),
        // SAFETY: pass unhandled Win32 messages through without alteration.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

fn paint(hwnd: HWND) {
    let input = INPUT.get();
    let choice = input.candidate();
    let typed = if let Some(a) = choice {
        format!("{}     打开{}", a.code(), a.label())
    } else if input.text().is_empty() {
        "输入直通编码".to_string()
    } else {
        input.text().to_string()
    };
    let help = if choice.is_none() && input.text().len() >= 3 {
        "未匹配，请按退格修改"
    } else {
        "oju   记事本          ojs   计算器"
    };
    // SAFETY: BeginPaint and EndPaint are paired. Each font is restored
    // before deletion, and DrawTextW uses a live, length-delimited buffer.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        if !dc.is_null() {
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            FillRect(dc, &rect, GetSysColorBrush(COLOR_WINDOW));
            SetBkMode(dc, TRANSPARENT as i32);
            for (label, top, bottom, height, weight, color) in [
                ("WubiLex  /  直通", 6, 31, 14, 500, COLOR_WINDOWTEXT),
                (typed.as_str(), 32, 81, 25, 600, COLOR_HIGHLIGHT),
                (help, 83, 112, 16, 400, COLOR_WINDOWTEXT),
                (
                    "空格或回车确认     Esc 取消     12 秒无操作关闭",
                    118,
                    150,
                    13,
                    400,
                    COLOR_WINDOWTEXT,
                ),
            ] {
                let font = CreateFontW(
                    -height * rect.bottom / 156,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.into(),
                    0,
                    0,
                    CLEARTYPE_QUALITY.into(),
                    0,
                    w!("Microsoft YaHei UI"),
                );
                let old = if !font.is_null() {
                    SelectObject(dc, font)
                } else {
                    null_mut()
                };
                SetTextColor(dc, GetSysColor(color));
                let mut area = RECT {
                    left: 4,
                    right: rect.right - 4,
                    top: top * rect.bottom / 156,
                    bottom: bottom * rect.bottom / 156,
                };
                let text: Vec<_> = label.encode_utf16().collect();
                DrawTextW(
                    dc,
                    text.as_ptr(),
                    text.len() as i32,
                    &mut area,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
                if !old.is_null() {
                    SelectObject(dc, old);
                }
                if !font.is_null() {
                    DeleteObject(font);
                }
            }
        }
        EndPaint(hwnd, &ps);
    }
}

#[derive(Default)]
pub(super) struct Controls {
    shortcut: Shortcut,
    listener: Option<Listener>,
    status: String,
    error: String,
}
impl Controls {
    pub(super) fn active(&self) -> Option<&'static str> {
        self.listener.as_ref().map(|_| self.shortcut.label())
    }
    pub(super) fn poll(&mut self) {
        let Some(listener) = &self.listener else {
            return;
        };
        while let Ok(event) = listener.events.try_recv() {
            match event {
                Ok(action) => {
                    self.status = format!("已请求打开{}", action.label());
                    self.error.clear();
                }
                Err(e) => {
                    self.error = e.to_string();
                }
            }
        }
        if listener.ended() {
            self.listener = None;
            self.status.clear();
            self.error = "快捷键服务已停止，请重新启用".into();
        }
    }
    pub(super) fn show(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui;
        let active = self.listener.is_some();
        ui.horizontal_wrapped(|ui| {
            ui.strong("跨应用直通");
            ui.add_enabled_ui(!active, |ui| {
                egui::ComboBox::from_id_salt("direct_hotkey")
                    .selected_text(self.shortcut.label())
                    .show_ui(ui, |ui| {
                        for key in Shortcut::ALL {
                            ui.selectable_value(&mut self.shortcut, key, key.label());
                        }
                    });
            });
            if active {
                ui.colored_label(super::ACCENT, "已启用");
                if ui.button("停用快捷键").clicked() {
                    self.listener = None;
                    self.status = "快捷键已释放".into();
                    self.error.clear();
                }
            } else if super::primary_button(ui, true, "启用快捷键").clicked() {
                self.status.clear();
                match Listener::start(self.shortcut) {
                    Ok(listener) => {
                        self.listener = Some(listener);
                        self.error.clear();
                    }
                    Err(e) => {
                        self.error = if e.raw_os_error() == Some(1409) {
                            format!("{} 已被占用，请换一个快捷键", self.shortcut.label())
                        } else {
                            format!(
                                "无法启用 {}，请换一个快捷键或重试。{e}",
                                self.shortcut.label()
                            )
                        };
                    }
                }
            }
        });
        ui.label("在其他软件中按快捷键，看到直通小窗后输入 oju 或 ojs，按空格或回车确认。");
        super::weak_note(
            ui,
            "Esc、切换窗口或 12 秒无操作可取消。仅本次运行有效，最小化后仍可使用，退出时释放快捷键。",
        );
        if !self.error.is_empty() {
            super::warn_note(ui, &self.error);
        } else if !self.status.is_empty() {
            ui.label(&self.status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hotkey_conflict_drop_and_immediate_reregistration() {
        // An uncommon test chord. Never synthesize input or launch an app.
        let keys = (MOD_ALT | MOD_SHIFT | MOD_CONTROL, VK_F19);
        let registration = Listener::register(keys).unwrap();
        assert!(!registration.ended());
        assert!(Listener::register(keys).is_err());
        drop(registration);
        drop(Listener::register(keys).unwrap());
    }
    #[test]
    fn keyboard_confirmation_backspace_and_cancellation() {
        for (last, confirm, expected) in [
            (VK_U, VK_SPACE, Action::Notepad),
            (VK_S, VK_RETURN, Action::Calculator),
        ] {
            let mut input = Input::default();
            for k in [VK_O, VK_J, VK_X, VK_BACK, last] {
                assert_eq!(key(&mut input, k), Outcome::Show);
            }
            assert_eq!(key(&mut input, confirm), Outcome::Open(expected));
            assert_eq!(key(&mut input, confirm), Outcome::Show);
            for k in [VK_O, VK_J, last] {
                key(&mut input, k);
            }
            assert_eq!(key(&mut input, VK_ESCAPE), Outcome::Cancel);
            assert_eq!(key(&mut input, confirm), Outcome::Show);
        }
    }

    /// Real Win32 window and message pump on a disposable desktop. Never
    /// activate that desktop, type into another application or start a process.
    #[test]
    fn isolated_popup_accepts_own_input_and_clears_on_cancel() {
        use windows_sys::Win32::System::StationsAndDesktops::*;
        struct TestDesktop {
            original: HDESK,
            isolated: HDESK,
        }
        impl Drop for TestDesktop {
            fn drop(&mut self) {
                // SAFETY: popup was destroyed before this guard.
                unsafe {
                    SetThreadDesktop(self.original);
                    CloseDesktop(self.isolated);
                }
            }
        }
        let name: Vec<u16> = format!("WubiLex-Test-{}\0", uuid::Uuid::new_v4())
            .encode_utf16()
            .collect();
        // SAFETY: this test thread owns no windows until it selects its own
        // desktop. The input desktop is never switched.
        unsafe {
            let id = GetCurrentThreadId();
            let original = GetThreadDesktop(id);
            assert!(!original.is_null());
            let isolated = CreateDesktopW(
                name.as_ptr(),
                null(),
                null(),
                0,
                DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS,
                null(),
            );
            assert!(!isolated.is_null(), "{}", io::Error::last_os_error());
            let _guard = TestDesktop { original, isolated };
            assert_ne!(
                SetThreadDesktop(isolated),
                0,
                "{}",
                io::Error::last_os_error()
            );
            let mut popup = Popup::new(id).unwrap();
            if GetForegroundWindow().is_null() {
                assert!(popup.toggle().is_err());
                assert_eq!(IsWindowVisible(popup.hwnd), 0);
            }
            popup.isolated_desktop = true;
            popup.toggle().unwrap();
            assert_ne!(IsWindowVisible(popup.hwnd), 0);
            assert_eq!(GetFocus(), popup.hwnd);
            assert_ne!(UpdateWindow(popup.hwnd), 0);
            let (tx, rx) = mpsc::sync_channel(8);
            let send = |message, wp, lp| assert_ne!(PostMessageW(popup.hwnd, message, wp, lp), 0);
            let press = |k: u16| send(WM_KEYDOWN, k.into(), 0);
            let activate =
                || assert_ne!(PostThreadMessageW(id, WM_HOTKEY, HOTKEY_ID as usize, 0), 0);
            for cancel in [WM_TIMER, WM_CLOSE, WM_ACTIVATE, WM_KILLFOCUS] {
                for k in [VK_O, VK_J, VK_S] {
                    press(k);
                }
                send(cancel, if cancel == WM_TIMER { INACTIVITY } else { 0 }, 0);
                press(VK_RETURN);
                activate();
                press(VK_SPACE);
            }
            for k in [VK_O, VK_J, VK_U, VK_ESCAPE] {
                press(k);
            }
            activate();
            for k in [VK_O, VK_J, VK_U] {
                press(k);
            }
            send(WM_KEYDOWN, VK_U.into(), 1 << 30);
            press(VK_SPACE);
            press(VK_RETURN);
            activate();
            for k in [VK_O, VK_J, VK_S, VK_RETURN] {
                press(k);
            }
            PostQuitMessage(0);
            popup.run(&tx, &AtomicBool::new(false), |_| Ok(()));
            assert_eq!(
                rx.try_iter().collect::<io::Result<Vec<_>>>().unwrap(),
                [Action::Notepad, Action::Calculator]
            );
            assert_eq!(IsWindowVisible(popup.hwnd), 0);
            assert_eq!(INPUT.get(), Input::default());
        }
    }
}
