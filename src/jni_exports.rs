//! GAIA-TV OS — Points d'entrée JNI `NativeBridge` (`src/jni_exports.rs`, Lot 10.2)

#![cfg(target_os = "android")]

use crate::app_state::{
    BOOT_WATCHDOG, PANIC_COMBO, PENDING_JAVA_CMDS, RAM_IPC, REMOTE_PENDING_CMD,
};
use jni::objects::JClass;
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use std::sync::atomic::Ordering;
use std::time::Instant;

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeOnKeyDown(
    _env: JNIEnv,
    _class: JClass,
    key_code: jint,
) {
    if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        let now = Instant::now();
        match key_code {
            19 => {
                st.on_dpad(0, -1, now);
                REMOTE_PENDING_CMD.store(3, Ordering::Relaxed);
            }
            20 => {
                st.on_dpad(0, 1, now);
                REMOTE_PENDING_CMD.store(4, Ordering::Relaxed);
            }
            21 => {
                st.on_dpad(-1, 0, now);
                REMOTE_PENDING_CMD.store(1, Ordering::Relaxed);
            }
            22 => {
                st.on_dpad(1, 0, now);
                REMOTE_PENDING_CMD.store(2, Ordering::Relaxed);
            }
            23 | 66 | 96 => st.on_select(now),
            4 | 97 | 111 => st.on_back(now),
            102 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(7, Ordering::Relaxed);
            }
            103 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(8, Ordering::Relaxed);
            }
            110 => {
                st.touch(now);
                REMOTE_PENDING_CMD.store(16, Ordering::Relaxed);
            }
            _ => st.touch(now),
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeTick(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        st.tick_frame(Instant::now(), 0.12);
    }
    if let Ok(mut ipc_lock) = RAM_IPC.lock() {
        if let Some(ref mut ipc) = *ipc_lock {
            ipc.poll_commands(|cmd| {
                log::info!("GAIA-IPC-CMD : {}", cmd);
                if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
                    if q.len() < 32 {
                        q.push_back(cmd.to_string());
                    }
                }
            });
        }
    }
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        if let Some(ref mut watchdog) = *w {
            watchdog.tick_stability();
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativePollLaunchTarget(
    env: JNIEnv,
    _class: JClass,
) -> jstring {
    if let Ok(mut ipc_lock) = RAM_IPC.lock() {
        if let Some(ref mut ipc) = *ipc_lock {
            ipc.poll_commands(|cmd| {
                log::info!("GAIA-IPC-CMD : {}", cmd);
                if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
                    if q.len() < 32 {
                        q.push_back(cmd.to_string());
                    }
                }
            });
        }
    }
    if let Ok(mut q) = PENDING_JAVA_CMDS.lock() {
        if let Some(cmd) = q.pop_front() {
            let payload = format!("SYS:{}", cmd);
            return env
                .new_string(&payload)
                .map(|s| s.into_raw())
                .unwrap_or_else(|_| std::ptr::null_mut());
        }
    }
    let payload = if let Ok(mut st) = crate::spatial_os::global_state().lock() {
        match st.take_launch_target() {
            crate::spatial_os::LaunchTarget::None => return std::ptr::null_mut(),
            crate::spatial_os::LaunchTarget::AndroidApp(pkg) => format!("APP:{}", pkg),
            crate::spatial_os::LaunchTarget::DoomWad(wad, map) => format!("WAD:{}:{}", wad, map),
            crate::spatial_os::LaunchTarget::RetroGame(id, system, core, rom_tag) => format!("GAME:{}:{}:{}:{}", id, system, core, rom_tag),
            crate::spatial_os::LaunchTarget::TvSource(src) => format!("HDMI:{}", src),
            crate::spatial_os::LaunchTarget::SystemAction(act) => format!("SYS:{}", act),
        }
    } else {
        return std::ptr::null_mut();
    };

    env.new_string(&payload)
        .map(|s| s.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeSetAudioMuted(
    _env: JNIEnv,
    _class: JClass,
    muted: jni::sys::jboolean,
) {
    crate::audio::set_audio_muted(muted != 0);
    log::info!("GAIA-JNI-AUDIOFOCUS : Sourdine = {}", muted != 0);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeEvaluateBoot(
    _env: JNIEnv,
    _class: JClass,
    prev_crashes: jint,
    last_boot_epoch_s: jlong,
) -> jint {
    let watchdog = crate::fail_safe::BootWatchdog::evaluate_boot(prev_crashes as u8, last_boot_epoch_s as u64);
    let mode_val = match watchdog.mode {
        crate::fail_safe::RecoveryMode::Normal => 0,
        crate::fail_safe::RecoveryMode::SafeModeMinimal => 1,
        crate::fail_safe::RecoveryMode::FallbackSystemLauncher => 2,
    };
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        *w = Some(watchdog);
    }
    if let Ok(mut ipc_lock) = RAM_IPC.lock() {
        if ipc_lock.is_none() {
            if let Ok(ipc) = crate::fail_safe::RamOnlyIpc::bind_nonblocking() {
                *ipc_lock = Some(ipc);
            }
        }
    }
    mode_val
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeTickStability(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if let Ok(mut w) = BOOT_WATCHDOG.lock() {
        if let Some(ref mut watchdog) = *w {
            return if watchdog.tick_stability() { 1 } else { 0 };
        }
    }
    0
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeOnKeyEvent(
    _env: JNIEnv,
    _class: JClass,
    key_code: jint,
    is_down: jboolean,
) -> jboolean {
    if let Ok(mut combo) = PANIC_COMBO.lock() {
        if combo.on_key_event(key_code, is_down != 0) {
            return 1;
        }
    }
    0
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeDispatchVoiceIntent(
    mut env: JNIEnv,
    _class: JClass,
    spoken: jni::objects::JString,
) -> jstring {
    let text: String = env
        .get_string(&spoken)
        .map(|s| s.into())
        .unwrap_or_default();
    let json = crate::voice_local::execute_local_voice_query(&text).to_json();
    env.new_string(&json)
        .map(|s| s.into_raw())
        .unwrap_or_else(|_| std::ptr::null_mut())
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_gaiatv_gaia_NativeBridge_nativeNotifyOesFrame(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
    pos_ms: jlong,
    dur_ms: jlong,
    playing: jboolean,
) {
    crate::media_oes::notify_oes_frame(
        width.max(0) as u32,
        height.max(0) as u32,
        pos_ms.max(0) as u64,
        dur_ms.max(0) as u64,
        playing != 0,
    );
}
