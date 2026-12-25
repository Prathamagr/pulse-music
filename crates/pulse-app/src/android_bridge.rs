#![cfg(target_os = "android")]

use std::ffi::c_void;
use std::sync::OnceLock;

use jni::objects::{GlobalRef, JClass, JString, JValue};
use jni::{JNIEnv, JavaVM};
use pulse_core::bridge::{BridgeCommand, BridgeEvent, PlaybackSnapshot, ScannedTrack, TextPromptPurpose};

use crate::push_bridge_event;

struct JvmHandle {
    vm_ptr: usize,
    activity: GlobalRef,
}

static JVM: OnceLock<JvmHandle> = OnceLock::new();
static PENDING_PURPOSE: OnceLock<std::sync::Mutex<Option<TextPromptPurpose>>> = OnceLock::new();

pub fn init_jvm(vm_ptr: *mut c_void, activity_ptr: *mut c_void) {
    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }.expect("valid JavaVM");
    let env = vm.attach_current_thread().expect("attach thread");
    let local_obj = unsafe { jni::objects::JObject::from_raw(activity_ptr.cast()) };
    let global_ref = env.new_global_ref(local_obj).expect("global activity ref");
    let _ = JVM.set(JvmHandle {
        vm_ptr: vm_ptr as usize,
        activity: global_ref,
    });
}

fn with_activity<F>(f: F)
where
    F: FnOnce(&mut JNIEnv, &jni::objects::JObject),
{
    let Some(h) = JVM.get() else {
        return;
    };
    let Ok(vm) = (unsafe { JavaVM::from_raw(h.vm_ptr as *mut jni::sys::JavaVM) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    f(&mut env, h.activity.as_obj());
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

pub fn handle_command(cmd: BridgeCommand) {
    match cmd {
        BridgeCommand::RequestPermissionsAndScan => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "requestPermissionsAndScan", "()V", &[]);
            });
        }
        BridgeCommand::PlayTrack {
            path,
            content_uri,
            title,
            artist,
            album,
            duration_ms,
            speed,
            background_play,
        } => {
            with_activity(|env, act| {
                let jpath = env.new_string(&path).unwrap();
                let juri = env.new_string(content_uri.as_deref().unwrap_or("")).unwrap();
                let jtitle = env.new_string(&title).unwrap();
                let jartist = env.new_string(&artist).unwrap();
                let jalbum = env.new_string(&album).unwrap();
                let _ = env.call_method(
                    act,
                    "playTrack",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JFZ)V",
                    &[
                        JValue::Object(jpath.as_ref()),
                        JValue::Object(juri.as_ref()),
                        JValue::Object(jtitle.as_ref()),
                        JValue::Object(jartist.as_ref()),
                        JValue::Object(jalbum.as_ref()),
                        JValue::Long(duration_ms as i64),
                        JValue::Float(speed),
                        JValue::Bool(background_play as u8),
                    ],
                );
            });
        }
        BridgeCommand::Pause => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "pausePlayback", "()V", &[]);
            });
        }
        BridgeCommand::Resume => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "resumePlayback", "()V", &[]);
            });
        }
        BridgeCommand::Stop => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "stopPlayback", "()V", &[]);
            });
        }
        BridgeCommand::SeekTo(ms) => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "seekTo", "(J)V", &[JValue::Long(ms as i64)]);
            });
        }
        BridgeCommand::SetSpeed(speed) => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "setSpeed", "(F)V", &[JValue::Float(speed)]);
            });
        }
        BridgeCommand::SetBackgroundPlay(enabled) => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "setBackgroundPlay", "(Z)V", &[JValue::Bool(enabled as u8)]);
            });
        }
        BridgeCommand::SetEqualizer {
            enabled,
            bands_mb,
            bass_boost,
        } => {
            with_activity(|env, act| {
                let _ = env.call_method(
                    act,
                    "setEqualizer",
                    "(ZIIIIII)V",
                    &[
                        JValue::Bool(enabled as u8),
                        JValue::Int(bands_mb[0] as i32),
                        JValue::Int(bands_mb[1] as i32),
                        JValue::Int(bands_mb[2] as i32),
                        JValue::Int(bands_mb[3] as i32),
                        JValue::Int(bands_mb[4] as i32),
                        JValue::Int(bass_boost as i32),
                    ],
                );
            });
        }
        BridgeCommand::SetNoisyPause(enabled) => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "setNoisyPause", "(Z)V", &[JValue::Bool(enabled as u8)]);
            });
        }
        BridgeCommand::OpenImportFilePicker => {
            with_activity(|env, act| {
                let _ = env.call_method(act, "openImportFilePicker", "()V", &[]);
            });
        }
        BridgeCommand::OpenExportBackupPicker {
            suggested_name,
            json_payload,
        } => {
            with_activity(|env, act| {
                let jname = env.new_string(&suggested_name).unwrap();
                let jjson = env.new_string(&json_payload).unwrap();
                let _ = env.call_method(
                    act,
                    "openExportBackupPicker",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                    &[JValue::Object(jname.as_ref()), JValue::Object(jjson.as_ref())],
                );
            });
        }
        BridgeCommand::OpenTextPrompt {
            purpose,
            title,
            initial,
            hint,
        } => {
            let slot = PENDING_PURPOSE.get_or_init(|| std::sync::Mutex::new(None));
            if let Ok(mut g) = slot.lock() {
                *g = Some(purpose);
            }
            with_activity(|env, act| {
                let jtitle = env.new_string(&title).unwrap();
                let jinit = env.new_string(&initial).unwrap();
                let jhint = env.new_string(&hint).unwrap();
                let _ = env.call_method(
                    act,
                    "openTextPrompt",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    &[JValue::Object(jtitle.as_ref()), JValue::Object(jinit.as_ref()), JValue::Object(jhint.as_ref())],
                );
            });
        }
        BridgeCommand::CopyToClipboard(text) => {
            with_activity(|env, act| {
                let jtxt = env.new_string(&text).unwrap();
                let _ = env.call_method(act, "copyToClipboard", "(Ljava/lang/String;)V", &[JValue::Object(jtxt.as_ref())]);
            });
        }
        BridgeCommand::LoadLyricsForPath(path) => {
            let lrc_path = if let Some(stem) = path.strip_suffix(".mp3").or_else(|| path.strip_suffix(".MP3")) {
                format!("{stem}.lrc")
            } else {
                format!("{path}.lrc")
            };
            let content = std::fs::read_to_string(&lrc_path).ok().or_else(|| {
                pulse_core::parse_mp3_file(std::path::Path::new(&path))
                    .ok()
                    .and_then(|m| m.embedded_lyrics)
            });
            push_bridge_event(BridgeEvent::LyricsLoaded { path, content });
        }
        BridgeCommand::ShowToast(msg) => {
            with_activity(|env, act| {
                let jmsg = env.new_string(&msg).unwrap();
                let _ = env.call_method(act, "showToast", "(Ljava/lang/String;)V", &[JValue::Object(jmsg.as_ref())]);
            });
        }
    }
}

// --- Native callbacks called by PulseActivity.java ---

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnLibraryScanned(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
    filtered_short: jni::sys::jint,
    filtered_non_mp3: jni::sys::jint,
) {
    if let Ok(s) = env.get_string(&json) {
        let raw: String = s.into();
        if let Ok(tracks) = serde_json::from_str::<Vec<ScannedTrack>>(&raw) {
            push_bridge_event(BridgeEvent::LibraryScanned {
                tracks,
                filtered_short_count: filtered_short.max(0) as usize,
                filtered_non_mp3_count: filtered_non_mp3.max(0) as usize,
            });
        }
    }
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnPermissionDenied(
    _env: JNIEnv,
    _class: JClass,
) {
    push_bridge_event(BridgeEvent::PermissionDenied);
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnPlaybackState(
    _env: JNIEnv,
    _class: JClass,
    is_playing: jni::sys::jboolean,
    pos_ms: jni::sys::jlong,
    dur_ms: jni::sys::jlong,
    completed: jni::sys::jboolean,
) {
    push_bridge_event(BridgeEvent::PlaybackState(PlaybackSnapshot {
        is_playing: is_playing != 0,
        position_ms: pos_ms.max(0) as u64,
        duration_ms: dur_ms.max(0) as u64,
        completed: completed != 0,
        active_path: None,
        audio_session_id: 0,
    }));
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnMediaAction(
    _env: JNIEnv,
    _class: JClass,
    action: jni::sys::jint,
) {
    match action {
        1 => push_bridge_event(BridgeEvent::MediaActionTogglePlay),
        2 => push_bridge_event(BridgeEvent::MediaActionNext),
        3 => push_bridge_event(BridgeEvent::MediaActionPrev),
        _ => {}
    }
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnSafeInsets(
    _env: JNIEnv,
    _class: JClass,
    top_dp: jni::sys::jfloat,
    bottom_dp: jni::sys::jfloat,
) {
    push_bridge_event(BridgeEvent::SafeInsets { top_dp, bottom_dp });
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnImportLoaded(
    mut env: JNIEnv,
    _class: JClass,
    filename: JString,
    payload: JString,
) {
    let fname: String = env.get_string(&filename).map(Into::into).unwrap_or_default();
    let data: String = env.get_string(&payload).map(Into::into).unwrap_or_default();
    push_bridge_event(BridgeEvent::ImportFileLoaded {
        filename: fname,
        payload: data,
    });
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnImportError(
    mut env: JNIEnv,
    _class: JClass,
    msg: JString,
) {
    let e: String = env.get_string(&msg).map(Into::into).unwrap_or_else(|_| "Unknown error".into());
    push_bridge_event(BridgeEvent::ImportError(e));
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnTextPromptSubmitted(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
) {
    let val: String = env.get_string(&text).map(Into::into).unwrap_or_default();
    let slot = PENDING_PURPOSE.get_or_init(|| std::sync::Mutex::new(None));
    let purpose = slot.lock().ok().and_then(|mut g| g.take());
    if let Some(p) = purpose {
        push_bridge_event(BridgeEvent::TextPromptSubmitted { purpose: p, text: val });
    }
}

#[no_mangle]
pub extern "C" fn Java_com_pratham_pulsemusic_PulseActivity_nativeOnLifecycle(
    _env: JNIEnv,
    _class: JClass,
    is_background: jni::sys::jboolean,
) {
    if is_background != 0 {
        push_bridge_event(BridgeEvent::AppLifecycleBackground);
    } else {
        push_bridge_event(BridgeEvent::AppLifecycleForeground);
    }
}
