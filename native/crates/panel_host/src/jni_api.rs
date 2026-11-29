//! JNI surface for dev.harrison.panellibgpui.bridge.Native (Kotlin object with @JvmStatic external funs).
//! All calls arrive on Minecraft's render thread. Panics are caught at the boundary and disable the host.
use crate::{gl_loader::GlLoader, host::Host};
use gpui::{px, size};
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::{JNI_FALSE, JNI_TRUE, jboolean, jfloat, jint, jstring},
};
use std::{cell::RefCell, panic::AssertUnwindSafe};

enum State {
    Uninit,
    Ready(Box<Host>),
    Failed,
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State::Uninit) };
}

fn guard<R>(default: R, f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(e) => {
            let msg = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            log::error!(target: "panel_host", "panic in native overlay, disabling: {}", msg.unwrap_or_default());
            STATE.with(|s| {
                if let Ok(mut s) = s.try_borrow_mut() {
                    *s = State::Failed;
                }
            });
            default
        }
    }
}

fn with_host<R>(default: R, f: impl FnOnce(&mut Host) -> R) -> R {
    guard(None, || {
        STATE.with(|s| match &mut *s.borrow_mut() {
            State::Ready(h) => Some(f(h)),
            _ => None,
        })
    })
    .unwrap_or(default)
}

fn jstr(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(|s| s.into())
}

fn to_jstring(env: &mut JNIEnv, s: Option<String>) -> jstring {
    match s {
        Some(s) => env.new_string(s).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut()),
        None => std::ptr::null_mut(),
    }
}

fn jb(b: bool) -> jboolean {
    if b { JNI_TRUE } else { JNI_FALSE }
}

/// Initialise lazily on the first frame (the GL context is current inside the present hook) and draw.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_frame(_env: JNIEnv, _c: JClass, w: jfloat, h: jfloat, scale: jfloat) -> jboolean {
    crate::logger::init();
    jb(guard(false, || {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if matches!(*s, State::Uninit) {
                let made = GlLoader::new().and_then(|loader| unsafe { Host::new(&mut |n| loader.load(n), size(px(w), px(h)), scale) });
                *s = match made {
                    Ok(h) => State::Ready(Box::new(h)),
                    Err(e) => {
                        log::error!(target: "panel_host", "overlay init failed: {e:#}");
                        State::Failed
                    }
                };
            }
            match &mut *s {
                State::Ready(host) => {
                    host.frame(w, h, scale);
                    true
                }
                _ => false,
            }
        })
    }))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_setTree(mut env: JNIEnv, _c: JClass, json: JString) {
    let Some(json) = jstr(&mut env, &json) else { return };
    with_host((), |h| {
        if let Err(e) = h.set_tree_json(&json) {
            log::error!(target: "panel_host", "bad UI tree: {e}");
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_pollEvents(mut env: JNIEnv, _c: JClass) -> jstring {
    let s = with_host(None, |h| h.drain_events_json());
    to_jstring(&mut env, s)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_mouseMove(_env: JNIEnv, _c: JClass, x: jfloat, y: jfloat) {
    with_host((), |h| h.mouse_move(x, y))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_mouseButton(_env: JNIEnv, _c: JClass, button: jint, pressed: jboolean, mods: jint) -> jboolean {
    jb(with_host(false, |h| h.mouse_button(button, pressed != 0, mods)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_scroll(_env: JNIEnv, _c: JClass, dx: jfloat, dy: jfloat) -> jboolean {
    jb(with_host(false, |h| h.scroll(dx, dy)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_key(_env: JNIEnv, _c: JClass, key: jint, action: jint, mods: jint) -> jboolean {
    jb(with_host(false, |h| h.key(key, action, mods)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_text(mut env: JNIEnv, _c: JClass, s: JString) -> jboolean {
    let Some(s) = jstr(&mut env, &s) else { return JNI_FALSE };
    jb(with_host(false, |h| h.text(&s)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_wantsMouse(_env: JNIEnv, _c: JClass, x: jfloat, y: jfloat) -> jboolean {
    jb(with_host(false, |h| h.wants_mouse(x, y)))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_wantsKeyboard(_env: JNIEnv, _c: JClass) -> jboolean {
    jb(with_host(false, |h| h.wants_keyboard()))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_cursor(_env: JNIEnv, _c: JClass) -> jint {
    with_host(0, |h| h.cursor())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_blur(_env: JNIEnv, _c: JClass) {
    with_host((), |h| h.blur())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_topPanel(mut env: JNIEnv, _c: JClass) -> jstring {
    let s = with_host(None, |h| h.top_panel());
    to_jstring(&mut env, s)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_debug(mut env: JNIEnv, _c: JClass) -> jstring {
    let s = guard(None, || {
        STATE.with(|s| match &*s.borrow() {
            State::Ready(h) => Some(h.debug_json()),
            State::Uninit => Some("{\"state\":\"uninit\"}".into()),
            State::Failed => Some("{\"state\":\"failed\"}".into()),
        })
    });
    to_jstring(&mut env, s)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_harrison_panellibgpui_bridge_Native_shutdown(_env: JNIEnv, _c: JClass) {
    guard((), || {
        STATE.with(|s| {
            if let State::Ready(h) = std::mem::replace(&mut *s.borrow_mut(), State::Failed) {
                h.shutdown();
            }
        })
    })
}
