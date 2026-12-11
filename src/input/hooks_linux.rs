use crate::config::AppId;
use std::sync::atomic::{AtomicBool, Ordering};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, ModMask};

static STOP_HOOKS: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    ToggleShell,
    OpenPalette,
    FocusApp(AppId),
    HotCornerTopLeft,
    EmergencyExit,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ModifierSnapshot {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

// Standard X11 KeySyms
const XK_BACKSPACE: u32 = 0xff08;
const XK_SPACE: u32 = 0x0020;
const XK_1: u32 = 0x0031;
const XK_2: u32 = 0x0032;
const XK_3: u32 = 0x0033;
const XK_4: u32 = 0x0034;
const XK_5: u32 = 0x0035;
const XK_SUPER_L: u32 = 0xffeb;
const XK_SUPER_R: u32 = 0xffec;

fn keysym_to_keycode(
    min_keycode: u8,
    keysyms_per_keycode: u8,
    keysyms: &[u32],
    target: u32,
) -> Option<u8> {
    if keysyms_per_keycode == 0 {
        return None;
    }
    let stride = keysyms_per_keycode as usize;
    for (idx, chunk) in keysyms.chunks(stride).enumerate() {
        if chunk.contains(&target) {
            return Some(min_keycode.saturating_add(idx as u8));
        }
    }
    None
}

/// Spawns a native X11 `XGrabKey` listener thread for `Super` (ToggleShell),
/// `Alt+Space` (OpenPalette), `Alt+1..5` (FocusApp), and `Ctrl+Alt+Shift+BackSpace`.
pub fn spawn_global_hooks(_live_mode: bool, callback: impl Fn(HotkeyEvent) + Send + 'static) {
    STOP_HOOKS.store(false, Ordering::SeqCst);
    std::thread::Builder::new()
        .name("vibe-x11-hooks".into())
        .spawn(move || {
            let Ok((conn, screen_num)) = x11rb::connect(None) else {
                return;
            };
            let setup = conn.setup();
            let root = setup.roots[screen_num].root;
            let min_kc = setup.min_keycode;
            let max_kc = setup.max_keycode;
            let count = max_kc.saturating_sub(min_kc).saturating_add(1);

            let Ok(cookie) = conn.get_keyboard_mapping(min_kc, count) else {
                return;
            };
            let Ok(reply) = cookie.reply() else {
                return;
            };

            let kc_super_l = keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_SUPER_L);
            let kc_super_r = keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_SUPER_R);
            let kc_space = keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_SPACE);
            let kc_bksp = keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_BACKSPACE);
            let kc_digits = [
                keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_1),
                keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_2),
                keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_3),
                keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_4),
                keysym_to_keycode(min_kc, reply.keysyms_per_keycode, &reply.keysyms, XK_5),
            ];

            // Grab across Lock (CapsLock) and M2 (NumLock) variants
            let lock_variants = [
                ModMask::from(0u16),
                ModMask::LOCK,
                ModMask::M2,
                ModMask::LOCK | ModMask::M2,
            ];

            let grab = |kc: Option<u8>, base_mod: ModMask| {
                if let Some(code) = kc {
                    for extra in lock_variants {
                        let _ = conn.grab_key(
                            false,
                            root,
                            base_mod | extra,
                            code,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                        );
                    }
                }
            };

            grab(kc_super_l, ModMask::from(0u16));
            grab(kc_super_r, ModMask::from(0u16));
            grab(kc_space, ModMask::M1);
            for kc in kc_digits {
                grab(kc, ModMask::M1);
            }
            grab(kc_bksp, ModMask::CONTROL | ModMask::M1 | ModMask::SHIFT);
            let _ = conn.flush();

            while !STOP_HOOKS.load(Ordering::SeqCst) {
                match conn.poll_for_event() {
                    Ok(Some(Event::KeyPress(ev))) => {
                        let code = ev.detail;
                        let st = ev.state;
                        let has_alt = st.contains(x11rb::protocol::xproto::KeyButMask::MOD1);
                        let has_ctrl = st.contains(x11rb::protocol::xproto::KeyButMask::CONTROL);
                        let has_shift = st.contains(x11rb::protocol::xproto::KeyButMask::SHIFT);

                        if Some(code) == kc_bksp && has_ctrl && has_alt && has_shift {
                            callback(HotkeyEvent::EmergencyExit);
                        } else if Some(code) == kc_super_l || Some(code) == kc_super_r {
                            callback(HotkeyEvent::ToggleShell);
                        } else if Some(code) == kc_space && has_alt && !has_ctrl && !has_shift {
                            callback(HotkeyEvent::OpenPalette);
                        } else if has_alt && !has_ctrl && !has_shift {
                            for (i, dkc) in kc_digits.iter().enumerate() {
                                if Some(code) == *dkc
                                    && let Some(app) = AppId::from_index(i)
                                {
                                    callback(HotkeyEvent::FocusApp(app));
                                }
                            }
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                    Err(_) => break,
                }
            }
        })
        .ok();
}

pub fn stop_global_hooks() {
    STOP_HOOKS.store(true, Ordering::SeqCst);
}
