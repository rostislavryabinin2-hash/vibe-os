use crate::config::AppId;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_MOUSEMOVE, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

const LLKHF_INJECTED_FLAG: u32 = 0x10;
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    ToggleShell,
    OpenPalette,
    FocusApp(AppId),
    HotCornerTopLeft,
    EmergencyExit,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WinTapDetector {
    win_down: bool,
    combo_used: bool,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ModifierSnapshot {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

fn is_win_vk(vk: u32) -> bool {
    vk == VK_LWIN.0 as u32 || vk == VK_RWIN.0 as u32
}

impl WinTapDetector {
    /// Clears stale state after Win+L (Secure Desktop swallows key-up events).
    pub fn reset_if_stale(&mut self) {
        self.win_down = false;
        self.combo_used = false;
    }

    pub fn on_key(&mut self, vk: u32, is_down: bool) -> Option<HotkeyEvent> {
        if is_win_vk(vk) {
            if is_down {
                if !self.win_down {
                    self.win_down = true;
                    self.combo_used = false;
                }
                None
            } else {
                let fire = self.win_down && !self.combo_used;
                self.win_down = false;
                self.combo_used = false;
                if fire {
                    Some(HotkeyEvent::ToggleShell)
                } else {
                    None
                }
            }
        } else {
            if self.win_down && is_down {
                self.combo_used = true;
            }
            None
        }
    }
}

pub fn match_hotkey(vk: u32, is_down: bool, mods: ModifierSnapshot) -> Option<HotkeyEvent> {
    if !is_down {
        return None;
    }

    if mods.ctrl && mods.alt && mods.shift && vk == VK_BACK.0 as u32 {
        return Some(HotkeyEvent::EmergencyExit);
    }

    if mods.alt && !mods.ctrl && !mods.shift {
        if vk == VK_SPACE.0 as u32 {
            return Some(HotkeyEvent::OpenPalette);
        }
        match vk {
            0x31 => return Some(HotkeyEvent::FocusApp(AppId::Antigravity)),
            0x32 => return Some(HotkeyEvent::FocusApp(AppId::Editor)),
            0x33 => return Some(HotkeyEvent::FocusApp(AppId::Gemini)),
            0x34 => return Some(HotkeyEvent::FocusApp(AppId::Chrome)),
            0x35 => return Some(HotkeyEvent::FocusApp(AppId::Happ)),
            _ => {}
        }
    }

    None
}

pub fn is_top_left_hot_corner(x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x <= 4 && y <= 4
}

/// Returns `true` when Live Mode should swallow a Windows shell escape shortcut
/// (Win key / Start menu, Win+D/E/R/Tab/X/S/I, Ctrl+Esc, Alt+Esc) so the user stays
/// inside VibeOS without accidentally surfacing Windows UI.
/// Never blocks `Ctrl+Alt+Shift+Backspace` (emergency exit) or Safe Mode keys.
pub fn should_swallow_windows_shell_key(
    vk: u32,
    win_held: bool,
    mods: ModifierSnapshot,
    live_mode: bool,
) -> bool {
    if !live_mode {
        return false;
    }
    if is_win_vk(vk) {
        return true;
    }
    if win_held {
        return true;
    }
    if vk == VK_ESCAPE.0 as u32 && (mods.ctrl || mods.alt) {
        return true;
    }
    false
}

struct HookRuntime {
    live_mode: bool,
    callback: Box<dyn Fn(HotkeyEvent) + Send + 'static>,
    win_tap: WinTapDetector,
    win_pressed_at: Option<Instant>,
    palette_key_held: bool,
    last_corner_fire: Option<Instant>,
}

static HOOK_STATE: OnceLock<Mutex<HookRuntime>> = OnceLock::new();

fn current_modifiers() -> ModifierSnapshot {
    unsafe {
        ModifierSnapshot {
            ctrl: (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0,
            alt: (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0,
            shift: (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0,
        }
    }
}

unsafe extern "system" fn kb_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if (kb.flags.0 & LLKHF_INJECTED_FLAG) != 0 {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        let msg = wparam.0 as u32;
        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

        if (is_down || is_up)
            && let Some(lock) = HOOK_STATE.get()
            && let Ok(mut rt) = lock.lock()
        {
            if is_up && kb.vkCode == VK_SPACE.0 as u32 {
                rt.palette_key_held = false;
            }

            // Reset stale Win state ONLY if Secure Desktop (Win+L) swallowed a prior key-up
            // (detected by a >2s gap since the last Win key event, not continuous auto-repeat).
            if is_down && is_win_vk(kb.vkCode) {
                if let Some(t) = rt.win_pressed_at
                    && t.elapsed() > Duration::from_secs(2)
                {
                    rt.win_tap.reset_if_stale();
                }
                rt.win_pressed_at = Some(Instant::now());
            } else if is_up && is_win_vk(kb.vkCode) {
                rt.win_pressed_at = None;
            }

            let mods = current_modifiers();
            let win_held_before = rt.win_tap.win_down;

            if let Some(ev) = match_hotkey(kb.vkCode, is_down, mods) {
                if ev == HotkeyEvent::OpenPalette {
                    if rt.palette_key_held {
                        return LRESULT(1);
                    }
                    rt.palette_key_held = true;
                    (rt.callback)(ev);
                    return LRESULT(1);
                }
                (rt.callback)(ev);
                // Swallow Alt+1..5 so Chrome/Antigravity don't also process tab switches
                if matches!(ev, HotkeyEvent::FocusApp(_)) {
                    return LRESULT(1);
                }
            } else if let Some(ev) = rt.win_tap.on_key(kb.vkCode, is_down) {
                (rt.callback)(ev);
                if rt.live_mode {
                    return LRESULT(1);
                }
            } else if should_swallow_windows_shell_key(
                kb.vkCode,
                win_held_before || rt.win_tap.win_down,
                mods,
                rt.live_mode,
            ) {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam.0 as u32 == WM_MOUSEMOVE {
        let ms = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if is_top_left_hot_corner(ms.pt.x, ms.pt.y)
            && let Some(lock) = HOOK_STATE.get()
            && let Ok(mut rt) = lock.lock()
        {
            let now = Instant::now();
            let allow = rt
                .last_corner_fire
                .map(|t| now.duration_since(t) >= Duration::from_millis(850))
                .unwrap_or(true);
            if allow {
                rt.last_corner_fire = Some(now);
                (rt.callback)(HotkeyEvent::HotCornerTopLeft);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Spawns a dedicated low-CPU Win32 hook thread listening for Win-tap, Alt+Space,
/// Alt+1..5, top-left hot corner, and Ctrl+Alt+Shift+Backspace emergency exit.
/// In `live_mode`, also swallows Windows Start/shell escape keys so Windows stays hidden.
pub fn spawn_global_hooks(live_mode: bool, callback: impl Fn(HotkeyEvent) + Send + 'static) {
    let _ = HOOK_STATE.set(Mutex::new(HookRuntime {
        live_mode,
        callback: Box::new(callback),
        win_tap: WinTapDetector::default(),
        win_pressed_at: None,
        palette_key_held: false,
        last_corner_fire: None,
    }));

    std::thread::Builder::new()
        .name("vibe-global-hooks".into())
        .spawn(|| unsafe {
            HOOK_THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
            let kb = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_hook_proc), None, 0);
            let ms = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0);
            let mut msg = MSG::default();
            // Strictly check `> 0` because GetMessageW returns -1 on error (BOOL(-1).as_bool() is true!)
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if let Ok(h) = kb {
                let _ = UnhookWindowsHookEx(h);
            }
            if let Ok(h) = ms {
                let _ = UnhookWindowsHookEx(h);
            }
            HOOK_THREAD_ID.store(0, Ordering::SeqCst);
        })
        .ok();
}

/// Posts `WM_QUIT` to the hook message loop so `UnhookWindowsHookEx` runs cleanly on exit.
pub fn stop_global_hooks() {
    let tid = HOOK_THREAD_ID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VK_LWIN_U32: u32 = 0x5B;
    const VK_E_U32: u32 = 0x45;
    const VK_BACK_U32: u32 = 0x08;
    const VK_SPACE_U32: u32 = 0x20;
    const VK_1_U32: u32 = 0x31;
    const VK_5_U32: u32 = 0x35;

    #[test]
    fn test_win_tap_ignored_when_combo_key_pressed() {
        let mut det = WinTapDetector::default();

        assert_eq!(det.on_key(VK_LWIN_U32, true), None);
        assert_eq!(det.on_key(VK_LWIN_U32, false), Some(HotkeyEvent::ToggleShell));

        assert_eq!(det.on_key(VK_LWIN_U32, true), None);
        assert_eq!(det.on_key(VK_E_U32, true), None);
        assert_eq!(det.on_key(VK_E_U32, false), None);
        assert_eq!(det.on_key(VK_LWIN_U32, false), None);

        // Simulated Win+L where Secure Desktop swallows Win key-up, then later fresh Win tap
        assert_eq!(det.on_key(VK_LWIN_U32, true), None);
        assert_eq!(det.on_key(0x4C, true), None);
        det.reset_if_stale();
        assert_eq!(det.on_key(VK_LWIN_U32, true), None);
        assert_eq!(det.on_key(VK_LWIN_U32, false), Some(HotkeyEvent::ToggleShell));
    }

    #[test]
    fn test_emergency_exit_combo_fires_immediately() {
        let mods = ModifierSnapshot {
            ctrl: true,
            alt: true,
            shift: true,
        };
        assert_eq!(
            match_hotkey(VK_BACK_U32, true, mods),
            Some(HotkeyEvent::EmergencyExit)
        );

        let alt_only = ModifierSnapshot {
            ctrl: false,
            alt: true,
            shift: false,
        };
        assert_eq!(
            match_hotkey(VK_SPACE_U32, true, alt_only),
            Some(HotkeyEvent::OpenPalette)
        );
        assert_eq!(
            match_hotkey(VK_1_U32, true, alt_only),
            Some(HotkeyEvent::FocusApp(AppId::Antigravity))
        );
        assert_eq!(
            match_hotkey(VK_5_U32, true, alt_only),
            Some(HotkeyEvent::FocusApp(AppId::Happ))
        );

        assert!(is_top_left_hot_corner(0, 0));
        assert!(is_top_left_hot_corner(4, 3));
        assert!(!is_top_left_hot_corner(20, 2));
    }

    #[test]
    fn test_live_mode_swallows_windows_escape_keys_but_safe_mode_does_not() {
        let none = ModifierSnapshot::default();
        let ctrl = ModifierSnapshot { ctrl: true, alt: false, shift: false };
        let alt = ModifierSnapshot { ctrl: false, alt: true, shift: false };
        let vk_esc = VK_ESCAPE.0 as u32;

        // Live Mode blocks Win key, Win+E/D/Tab combos, Ctrl+Esc, Alt+Esc
        assert!(should_swallow_windows_shell_key(VK_LWIN_U32, false, none, true));
        assert!(should_swallow_windows_shell_key(VK_E_U32, true, none, true));
        assert!(should_swallow_windows_shell_key(vk_esc, false, ctrl, true));
        assert!(should_swallow_windows_shell_key(vk_esc, false, alt, true));
        // Normal typing keys are NOT swallowed in Live Mode
        assert!(!should_swallow_windows_shell_key(VK_E_U32, false, none, true));
        assert!(!should_swallow_windows_shell_key(vk_esc, false, none, true));

        // Safe Mode never blocks Windows system keys
        assert!(!should_swallow_windows_shell_key(VK_LWIN_U32, false, none, false));
        assert!(!should_swallow_windows_shell_key(VK_E_U32, true, none, false));
        assert!(!should_swallow_windows_shell_key(vk_esc, false, ctrl, false));
    }
}
