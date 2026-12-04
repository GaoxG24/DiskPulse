//! Android storage permission inspection & Settings launcher via JNI (`jni 0.22`).

#[cfg(target_os = "android")]
mod imp {
    use std::sync::OnceLock;

    use jni::objects::{JObject, JObjectArray, JString};
    use jni::{Env, JValue, JavaVM, jni_sig, jni_str};
    use winit::platform::android::activity::AndroidApp;

    static ANDROID_APP: OnceLock<AndroidApp> = OnceLock::new();

    /// Registers the active `AndroidApp` handle so JNI permission checks and intents can run.
    pub fn init(app: AndroidApp) {
        let _ = ANDROID_APP.set(app);
    }

    fn sdk_int(env: &mut Env<'_>) -> jni::errors::Result<i32> {
        env.get_static_field(
            jni_str!("android/os/Build$VERSION"),
            jni_str!("SDK_INT"),
            jni_sig!(jint),
        )?
        .i()
    }

    /// Returns `true` when Android has granted storage access (`MANAGE_EXTERNAL_STORAGE` on
    /// Android 11+, or `WRITE_EXTERNAL_STORAGE` on Android 7–10).
    pub fn has_all_files_access() -> bool {
        let Some(app) = ANDROID_APP.get() else {
            return true;
        };
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        let res = vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
            let sdk = sdk_int(env)?;
            if sdk >= 30 {
                env.call_static_method(
                    jni_str!("android/os/Environment"),
                    jni_str!("isExternalStorageManager"),
                    jni_sig!(() -> jboolean),
                    &[],
                )?
                .z()
            } else {
                let raw_act = app.activity_as_ptr() as jni::sys::jobject;
                let activity = unsafe { env.as_cast_raw::<JObject>(&raw_act)? };
                let perm = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                let rc = env
                    .call_method(
                        activity.as_ref(),
                        jni_str!("checkSelfPermission"),
                        jni_sig!((permission: java.lang.String) -> jint),
                        &[JValue::Object(perm.as_ref())],
                    )?
                    .i()?;
                Ok(rc == 0)
            }
        });
        res.unwrap_or(false)
    }

    fn start_settings_with_uri(
        env: &mut Env<'_>,
        activity: &JObject<'_>,
        action_name: &str,
        uri_text: &str,
    ) -> jni::errors::Result<()> {
        let action = env.new_string(action_name)?;
        let uri_str = env.new_string(uri_text)?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!((s: java.lang.String) -> android.net.Uri),
                &[JValue::Object(uri_str.as_ref())],
            )?
            .l()?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!((action: java.lang.String, uri: android.net.Uri) -> void),
            &[JValue::Object(action.as_ref()), JValue::Object(&uri)],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!((intent: android.content.Intent) -> void),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    }

    fn start_settings_action(
        env: &mut Env<'_>,
        activity: &JObject<'_>,
        action_name: &str,
    ) -> jni::errors::Result<()> {
        let action = env.new_string(action_name)?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!((action: java.lang.String) -> void),
            &[JValue::Object(action.as_ref())],
        )?;
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!((intent: android.content.Intent) -> void),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    }

    /// Opens Android's "All files access" toggle (API 30+) or runtime storage dialog (API < 30).
    pub fn request_all_files_access() {
        let Some(app) = ANDROID_APP.get() else {
            return;
        };
        let app_for_thread = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            let vm = unsafe { JavaVM::from_raw(app_for_thread.vm_as_ptr().cast()) };
            let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let sdk = sdk_int(env)?;
                let raw_act = app_for_thread.activity_as_ptr() as jni::sys::jobject;
                let activity = unsafe { env.as_cast_raw::<JObject>(&raw_act)? };

                if sdk >= 30 {
                    let pkg_obj = env
                        .call_method(
                            activity.as_ref(),
                            jni_str!("getPackageName"),
                            jni_sig!(() -> java.lang.String),
                            &[],
                        )?
                        .l()?;
                    let pkg_jstr = JString::cast_local(env, pkg_obj)?;
                    let pkg_name = pkg_jstr.try_to_string(env)?;
                    let pkg_uri = format!("package:{pkg_name}");

                    if start_settings_with_uri(
                        env,
                        activity.as_ref(),
                        "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION",
                        &pkg_uri,
                    )
                    .is_err()
                    {
                        if env.exception_check() {
                            env.exception_clear();
                        }
                        if start_settings_action(
                            env,
                            activity.as_ref(),
                            "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION",
                        )
                        .is_err()
                        {
                            if env.exception_check() {
                                env.exception_clear();
                            }
                            let _ = start_settings_with_uri(
                                env,
                                activity.as_ref(),
                                "android.settings.APPLICATION_DETAILS_SETTINGS",
                                &pkg_uri,
                            );
                        }
                    }
                } else {
                    let p1 = env.new_string("android.permission.READ_EXTERNAL_STORAGE")?;
                    let p2 = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
                    let perms = JObjectArray::<JString>::new(env, 2, &p1)?;
                    perms.set_element(env, 1, &p2)?;
                    env.call_method(
                        activity.as_ref(),
                        jni_str!("requestPermissions"),
                        jni_sig!((permissions: [java.lang.String], requestCode: jint) -> void),
                        &[JValue::Object(perms.as_ref()), JValue::Int(1001)],
                    )?;
                }
                Ok(())
            });
        }));
    }
}

#[cfg(target_os = "android")]
pub use imp::{has_all_files_access, init, request_all_files_access};

#[cfg(not(target_os = "android"))]
pub fn has_all_files_access() -> bool {
    true
}

#[cfg(not(target_os = "android"))]
pub fn request_all_files_access() {}
