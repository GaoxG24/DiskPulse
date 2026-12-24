#[cfg(target_os = "android")]
mod imp {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use jni::objects::{Global, JByteArray, JClass, JObject, JString, LoaderContext};
    use jni::{Env, JValue, JavaVM, jni_sig, jni_str};
    use winit::platform::android::activity::AndroidApp;

    use crate::core::rutas::Rutas;
    use crate::models::{
        Arch, Category, InstalledAppInfo, PermissionsState, RamStats, StorageStats, VolumeInfo,
    };

    static ANDROID_APP: OnceLock<AndroidApp> = OnceLock::new();
    static BRIDGE_VM: OnceLock<JavaVM> = OnceLock::new();
    static BRIDGE_CLS: OnceLock<Global<JClass<'static>>> = OnceLock::new();

    /// Called directly from `MainActivity.onCreate()` via `nativeInitBridge(AndroidBridge::class.java)`.
    /// Caches the exact `JavaVM` and `Global<JClass>` on the Java UI thread with zero ClassLoader risk.
    pub fn register_bridge_from_java<'local>(
        mut unowned_env: jni::EnvUnowned<'local>,
        bridge_cls: JClass<'local>,
    ) {
        let _ = unowned_env
            .with_env(|env| -> jni::errors::Result<()> {
                if let Ok(vm) = env.get_java_vm() {
                    let _ = BRIDGE_VM.set(vm);
                }
                let global = env.new_global_ref(&bridge_cls)?;
                let _ = BRIDGE_CLS.set(global);
                Ok(())
            })
            .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
    }

    /// Registers `AndroidApp` and ensures `com.diskpulse.app.AndroidBridge` is cached.
    pub fn init(app: AndroidApp) {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        if BRIDGE_CLS.get().is_none() {
            let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let raw_act = app.activity_as_ptr() as jni::sys::jobject;
                let cls = if !raw_act.is_null() {
                    let activity = unsafe { env.as_cast_raw::<JObject>(&raw_act)? };
                    LoaderContext::FromObject(activity.as_ref()).load_class(
                        env,
                        jni_str!("com.diskpulse.app.AndroidBridge"),
                        true,
                    )
                } else {
                    env.find_class(jni_str!("com/diskpulse/app/AndroidBridge"))
                }?;
                let cls_ref: &JClass<'_> = cls.as_ref();
                let global = env.new_global_ref(cls_ref)?;
                let _ = BRIDGE_CLS.set(global);
                Ok(())
            });
        }
        let _ = BRIDGE_VM.set(vm);
        let _ = ANDROID_APP.set(app);
    }

    fn with_bridge<T, F>(f: F) -> Option<T>
    where
        F: FnOnce(&mut Env<'_>, &Global<JClass<'static>>) -> jni::errors::Result<T>,
    {
        let cls = BRIDGE_CLS.get()?;
        if let Some(vm) = BRIDGE_VM.get() {
            return vm.attach_current_thread(|env| f(env, cls)).ok();
        }
        let app = ANDROID_APP.get()?;
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
        vm.attach_current_thread(|env| f(env, cls)).ok()
    }

    fn call_str(method: &str) -> Option<String> {
        with_bridge(|env, cls| {
            let name = jni::strings::JNIString::from(method);
            let obj = env
                .call_static_method(cls, &name, jni_sig!(() -> java.lang.String), &[])?
                .l()?;
            let jstr = JString::cast_local(env, obj)?;
            jstr.try_to_string(env)
        })
    }

    fn call_bool(method: &str) -> bool {
        with_bridge(|env, cls| {
            let name = jni::strings::JNIString::from(method);
            env.call_static_method(cls, &name, jni_sig!(() -> jboolean), &[])?
                .z()
        })
        .unwrap_or(false)
    }

    fn call_void(method: &str) {
        let _ = with_bridge(|env, cls| {
            let name = jni::strings::JNIString::from(method);
            env.call_static_method(cls, &name, jni_sig!(() -> void), &[])?;
            Ok(())
        });
    }

    fn call_void_str(method: &str, arg: &str) {
        let _ = with_bridge(|env, cls| {
            let name = jni::strings::JNIString::from(method);
            let jarg = env.new_string(arg)?;
            env.call_static_method(
                cls,
                &name,
                jni_sig!((s: java.lang.String) -> void),
                &[JValue::Object(jarg.as_ref())],
            )?;
            Ok(())
        });
    }

    pub fn resume_counter() -> i32 {
        with_bridge(|env, cls| {
            env.call_static_method(cls, jni_str!("getResumeCounter"), jni_sig!(() -> jint), &[])?
                .i()
        })
        .unwrap_or(0)
    }

    pub fn set_can_go_back(v: bool) {
        let _ = with_bridge(|env, cls| {
            env.call_static_method(
                cls,
                jni_str!("setCanGoBack"),
                jni_sig!((value: jboolean) -> void),
                &[JValue::Bool(v)],
            )?;
            Ok(())
        });
    }

    pub fn back_counter() -> i32 {
        with_bridge(|env, cls| {
            env.call_static_method(cls, jni_str!("getBackCounter"), jni_sig!(() -> jint), &[])?
                .i()
        })
        .unwrap_or(0)
    }

    pub fn set_system_bar_appearance(dark_bg: bool) {
        let _ = with_bridge(|env, cls| {
            env.call_static_method(
                cls,
                jni_str!("setSystemBarAppearance"),
                jni_sig!((darkBackground: jboolean) -> void),
                &[JValue::Bool(dark_bg)],
            )?;
            Ok(())
        });
    }

    pub fn system_bar_insets_dp() -> (f32, f32, f32, f32) {
        if let Some(raw) = call_str("getSystemBarInsetsDp") {
            let mut it = raw.split('|').filter_map(|p| p.parse::<f32>().ok());
            let t = it.next().unwrap_or(0.0).max(0.0);
            let b = it.next().unwrap_or(0.0).max(0.0);
            let l = it.next().unwrap_or(0.0).max(0.0);
            let r = it.next().unwrap_or(0.0).max(0.0);
            return (t, b, l, r);
        }
        (0.0, 0.0, 0.0, 0.0)
    }

    pub fn files_dir() -> PathBuf {
        call_str("getFilesDirPath")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/storage/emulated/0"))
    }

    pub fn internal_root() -> PathBuf {
        call_str("getInternalRootPath")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/storage/emulated/0"))
    }

    pub fn downloads_dir() -> PathBuf {
        call_str("getDownloadsPath")
            .map(PathBuf::from)
            .unwrap_or_else(|| internal_root().join("Download"))
    }

    pub fn system_lang() -> String {
        call_str("getSystemLang").unwrap_or_else(|| "es".to_string())
    }

    pub fn read_permissions() -> PermissionsState {
        PermissionsState {
            all_files: call_bool("hasAllFilesAccess"),
            media: call_bool("hasMediaAccess"),
            usage: call_bool("hasUsageAccess"),
            notifications: call_bool("hasNotificationsPerm"),
        }
    }

    pub fn request_startup_runtime_perms() { call_void("requestStartupRuntimePerms"); }
    pub fn request_all_files() { call_void("requestAllFilesAccess"); }
    pub fn request_media() { call_void("requestMediaPerms"); }
    pub fn request_usage() { call_void("requestUsageAccess"); }
    pub fn request_app_details() { call_void("requestAppDetailsSettings"); }
    pub fn request_notifications() { call_void("requestNotificationsPerm"); }

    pub fn internal_storage_stats() -> StorageStats {
        if let Some(raw) = call_str("getInternalStorageStats") {
            let parts: Vec<u64> = raw.split('|').filter_map(|p| p.parse::<u64>().ok()).collect();
            if parts.len() >= 2 {
                return StorageStats { total: parts[0], free: parts[1] };
            }
        }
        StorageStats::default()
    }

    pub fn ram_stats() -> RamStats {
        let mut total = 0u64;
        let mut available = 0u64;
        if let Some(raw) = call_str("getRamStats") {
            let parts: Vec<u64> = raw.split('|').filter_map(|p| p.parse::<u64>().ok()).collect();
            if parts.len() >= 2 {
                total = parts[0];
                available = parts[1];
            }
        }
        RamStats {
            total,
            available,
            app_rss: super::read_process_ram_bytes(),
        }
    }

    pub fn category_sizes() -> Vec<(Category, Option<u64>)> {
        let raw = call_str("getCategorySizes").unwrap_or_default();
        let vals: Vec<i64> = raw.split('|').filter_map(|s| s.parse::<i64>().ok()).collect();
        let at = |idx: usize| -> Option<u64> {
            vals.get(idx).and_then(|v| if *v >= 0 { Some(*v as u64) } else { None })
        };
        vec![
            (Category::Images, at(0)),
            (Category::Videos, at(1)),
            (Category::Audio, at(2)),
            (Category::Docs, at(3)),
            (Category::Apps, at(5)),
            (Category::Downloads, at(4)),
        ]
    }

    pub fn list_extra_volumes() -> Vec<VolumeInfo> {
        let raw = call_str("listExtraVolumes").unwrap_or_default();
        raw.lines()
            .filter_map(|line| {
                let mut cols = line.split('\t');
                let root = PathBuf::from(cols.next()?);
                let name = cols.next()?.to_string();
                let total = cols.next()?.parse::<u64>().ok()?;
                let free = cols.next()?.parse::<u64>().ok()?;
                Some(VolumeInfo { root, name, total, free })
            })
            .collect()
    }

    pub fn list_installed_apps() -> Result<Vec<InstalledAppInfo>, String> {
        let raw = call_str("listInstalledApps").ok_or_else(|| "JNI unavailable".to_string())?;
        if raw.trim() == "ERR:NO_USAGE" {
            return Err("NO_USAGE".to_string());
        }
        let mut out = Vec::new();
        for line in raw.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 10 {
                continue;
            }
            let parse_u64 = |idx: usize| cols[idx].parse::<u64>().unwrap_or(0);
            let ext_raw = cols[5].parse::<i64>().unwrap_or(-1);
            out.push(InstalledAppInfo {
                pkg: cols[0].to_string(),
                name: cols[1].to_string(),
                app_bytes: parse_u64(2),
                data_bytes: parse_u64(3),
                cache_bytes: parse_u64(4),
                ext_cache_bytes: if ext_raw >= 0 { Some(ext_raw as u64) } else { None },
                last_used_ms: parse_u64(6),
                first_install_ms: parse_u64(7),
                is_system: cols[8] == "1",
                launchable: cols[9] == "1",
            });
        }
        out.sort_by(|a, b| {
            b.total_bytes()
                .cmp(&a.total_bytes())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    pub fn query_mediastore_files(rutas: &Rutas) -> Vec<Arch> {
        let raw = call_str("queryIndexedFiles").unwrap_or_default();
        let mut out = Vec::new();
        for line in raw.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 3 {
                continue;
            }
            let p = PathBuf::from(cols[0]);
            if rutas.is_forbidden(&p) {
                continue;
            }
            let size = cols[1].parse::<u64>().unwrap_or(0);
            let mtime = cols[2].parse::<u64>().unwrap_or(0);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if name.is_empty() || name.starts_with('.') {
                continue;
            }
            out.push(Arch::new(p, name, size, mtime, false));
        }
        out.sort_by(|a, b| b.size.cmp(&a.size));
        out
    }

    pub fn load_app_icon_rgba(pkg: &str) -> Option<(u32, u32, Vec<u8>)> {
        let bytes = with_bridge(|env, cls| {
            let jpkg = env.new_string(pkg)?;
            let obj = env
                .call_static_method(
                    cls,
                    jni_str!("getAppIconPng"),
                    jni_sig!((pkg: java.lang.String) -> jbyte[]),
                    &[JValue::Object(jpkg.as_ref())],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let arr = JByteArray::cast_local(env, obj)?;
            let vec = env.convert_byte_array(&arr)?;
            Ok(Some(vec))
        })??;
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        Some((img.width(), img.height(), img.into_raw()))
    }

    pub fn load_apk_icon_rgba(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
        let p_str = path.to_string_lossy();
        if let Some(Some(bytes)) = with_bridge(|env, cls| {
            let jpath = env.new_string(p_str.as_ref())?;
            let obj = env
                .call_static_method(
                    cls,
                    jni_str!("getApkIconPng"),
                    jni_sig!((path: java.lang.String) -> jbyte[]),
                    &[JValue::Object(jpath.as_ref())],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let arr = JByteArray::cast_local(env, obj)?;
            let vec = env.convert_byte_array(&arr)?;
            Ok(Some(vec))
        }) && let Ok(img) = image::load_from_memory(&bytes)
        {
            let rgba = img.thumbnail(96, 96).to_rgba8();
            return Some((rgba.width(), rgba.height(), rgba.into_raw()));
        }
        super::apk_zip_icon_fallback(path)
    }

    pub fn load_media_thumb_rgba(path: &std::path::Path, is_video: bool, max_dim: u32) -> Option<(u32, u32, Vec<u8>)> {
        let p_str = path.to_string_lossy();
        let bytes = with_bridge(|env, cls| {
            let jpath = env.new_string(p_str.as_ref())?;
            let obj = env
                .call_static_method(
                    cls,
                    jni_str!("getMediaThumbPng"),
                    jni_sig!((path: java.lang.String, isVideo: jboolean, maxDim: jint) -> jbyte[]),
                    &[
                        JValue::Object(jpath.as_ref()),
                        JValue::Bool(is_video),
                        JValue::Int(max_dim as i32),
                    ],
                )?
                .l()?;
            if obj.is_null() {
                return Ok(None);
            }
            let arr = JByteArray::cast_local(env, obj)?;
            let vec = env.convert_byte_array(&arr)?;
            Ok(Some(vec))
        })??;
        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
        Some((img.width(), img.height(), img.into_raw()))
    }

    pub fn launch_pick_files_for_shred() {
        call_void("launchPickFilesForShred");
    }

    pub fn take_picked_shred_paths() -> Vec<PathBuf> {
        call_str("takePickedShredPaths")
            .unwrap_or_default()
            .lines()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect()
    }

    pub fn launch_clear_app_cache() -> bool {
        call_bool("launchClearAppCache")
    }

    pub fn open_app_info(pkg: &str) {
        call_void_str("openAppInfo", pkg);
    }

    pub fn uninstall_app(pkg: &str) {
        call_void_str("uninstallApp", pkg);
    }

    pub fn open_file(path: &std::path::Path) -> bool {
        let p_str = path.to_string_lossy();
        with_bridge(|env, cls| {
            let jpath = env.new_string(p_str.as_ref())?;
            env.call_static_method(
                cls,
                jni_str!("openFileWithApp"),
                jni_sig!((path: java.lang.String) -> jboolean),
                &[JValue::Object(jpath.as_ref())],
            )?
            .z()
        })
        .unwrap_or(false)
    }

    pub fn local_wifi_ip() -> String {
        call_str("getLocalWifiIp").unwrap_or_default()
    }

    pub fn device_model_name() -> String {
        call_str("getDeviceModelName").unwrap_or_else(|| "Android".to_string())
    }

    pub fn set_multicast_lock(held: bool) {
        let _ = with_bridge(|env, cls| {
            env.call_static_method(
                cls,
                jni_str!("setMulticastLock"),
                jni_sig!((held: jboolean) -> void),
                &[JValue::Bool(held)],
            )?;
            Ok(())
        });
    }

    pub fn sync_low_space_monitor(enabled: bool) {
        let _ = with_bridge(|env, cls| {
            env.call_static_method(
                cls,
                jni_str!("syncLowSpaceMonitor"),
                jni_sig!((enabled: jboolean) -> void),
                &[JValue::Bool(enabled)],
            )?;
            Ok(())
        });
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_diskpulse_app_MainActivity_nativeInitBridge<'local>(
    env: jni::EnvUnowned<'local>,
    _activity: jni::objects::JObject<'local>,
    bridge_cls: jni::objects::JClass<'local>,
) {
    imp::register_bridge_from_java(env, bridge_cls);
}

#[cfg(target_os = "android")]
pub use imp::*;

#[cfg(not(target_os = "android"))]
mod desktop_fallback {
    use std::path::PathBuf;

    use crate::models::{
        Category, FileKind, InstalledAppInfo, PermissionsState, RamStats, StorageStats, VolumeInfo,
    };

    pub fn resume_counter() -> i32 { 1 }
    pub fn set_can_go_back(_v: bool) {}
    pub fn back_counter() -> i32 { 0 }
    pub fn set_system_bar_appearance(_dark_bg: bool) {}
    pub fn system_bar_insets_dp() -> (f32, f32, f32, f32) { (0.0, 0.0, 0.0, 0.0) }

    pub fn files_dir() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".config")
            .join("diskpulse-movil")
    }

    pub fn internal_root() -> PathBuf {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
    }

    pub fn downloads_dir() -> PathBuf {
        let dl = internal_root().join("Descargas");
        if dl.is_dir() {
            dl
        } else {
            internal_root().join("Downloads")
        }
    }

    pub fn system_lang() -> String {
        std::env::var("LANG").unwrap_or_else(|_| "es".to_string())
    }

    pub fn read_permissions() -> PermissionsState {
        PermissionsState {
            all_files: true,
            media: true,
            usage: true,
            notifications: true,
        }
    }

    pub fn request_startup_runtime_perms() {}
    pub fn request_all_files() {}
    pub fn request_media() {}
    pub fn request_usage() {}
    pub fn request_app_details() {}
    pub fn request_notifications() {}

    pub fn internal_storage_stats() -> StorageStats {
        #[cfg(unix)]
        {
            use std::ffi::CString;
            if let Ok(c_path) = CString::new(internal_root().to_string_lossy().as_bytes()) {
                unsafe {
                    let mut st: std::mem::MaybeUninit<libc_statvfs> = std::mem::MaybeUninit::uninit();
                    if statvfs(c_path.as_ptr(), st.as_mut_ptr()) == 0 {
                        let st = st.assume_init();
                        let frag = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize };
                        return StorageStats {
                            total: st.f_blocks * frag,
                            free: st.f_bavail * frag,
                        };
                    }
                }
            }
        }
        StorageStats {
            total: 128_000_000_000,
            free: 51_000_000_000,
        }
    }

    pub fn ram_stats() -> RamStats {
        let (mut total, mut available) = (0u64, 0u64);
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    if let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                        total = kb.saturating_mul(1024);
                    }
                } else if let Some(rest) = line.strip_prefix("MemAvailable:")
                    && let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok())
                {
                    available = kb.saturating_mul(1024);
                }
            }
        }
        RamStats {
            total,
            available,
            app_rss: super::read_process_ram_bytes(),
        }
    }

    #[cfg(unix)]
    #[repr(C)]
    struct libc_statvfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        f_files: u64,
        f_ffree: u64,
        f_favail: u64,
        f_fsid: u64,
        f_flag: u64,
        f_namemax: u64,
        __f_spare: [i32; 6],
    }

    #[cfg(unix)]
    unsafe extern "C" {
        fn statvfs(path: *const std::ffi::c_char, buf: *mut libc_statvfs) -> i32;
    }

    pub fn category_sizes() -> Vec<(Category, Option<u64>)> {
        let root = internal_root();
        let mut img = 0u64;
        let mut vid = 0u64;
        let mut aud = 0u64;
        let mut docs = 0u64;
        let mut dl = 0u64;
        let dl_dir = downloads_dir();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        crate::core::walk_tree(
            &root,
            &cancel,
            |dir, depth| {
                depth <= 4
                    && !dir
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with('.'))
            },
            |p, name, meta| {
                let sz = meta.len();
                if p.starts_with(&dl_dir) {
                    dl = dl.saturating_add(sz);
                }
                match FileKind::from_name(name, false) {
                    FileKind::Image => img = img.saturating_add(sz),
                    FileKind::Video => vid = vid.saturating_add(sz),
                    FileKind::Audio => aud = aud.saturating_add(sz),
                    FileKind::Doc => docs = docs.saturating_add(sz),
                    _ => {}
                }
            },
        );
        vec![
            (Category::Images, Some(img)),
            (Category::Videos, Some(vid)),
            (Category::Audio, Some(aud)),
            (Category::Docs, Some(docs)),
            (Category::Apps, Some(0)),
            (Category::Downloads, Some(dl)),
        ]
    }

    pub fn list_extra_volumes() -> Vec<VolumeInfo> { Vec::new() }

    pub fn list_installed_apps() -> Result<Vec<InstalledAppInfo>, String> {
        Ok(vec![InstalledAppInfo {
            pkg: "com.diskpulse.app".to_string(),
            name: "DiskPulse".to_string(),
            app_bytes: 18_400_000,
            data_bytes: 2_200_000,
            cache_bytes: 640_000,
            ext_cache_bytes: Some(320_000),
            last_used_ms: crate::core::now_ms(),
            first_install_ms: crate::core::now_ms().saturating_sub(1000 * 60 * 60 * 24 * 60),
            is_system: false,
            launchable: true,
        }])
    }

    pub fn launch_clear_app_cache() -> bool { false }
    pub fn open_app_info(_pkg: &str) {}
    pub fn uninstall_app(_pkg: &str) {}
    pub fn query_mediastore_files(_rutas: &crate::core::rutas::Rutas) -> Vec<crate::models::Arch> { Vec::new() }
    pub fn load_app_icon_rgba(_pkg: &str) -> Option<(u32, u32, Vec<u8>)> { None }
    pub fn load_apk_icon_rgba(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
        super::apk_zip_icon_fallback(path)
    }
    pub fn load_media_thumb_rgba(_path: &std::path::Path, _is_video: bool, _max_dim: u32) -> Option<(u32, u32, Vec<u8>)> { None }
    pub fn launch_pick_files_for_shred() {}
    pub fn take_picked_shred_paths() -> Vec<PathBuf> { Vec::new() }

    pub fn open_file(path: &std::path::Path) -> bool {
        opener::open(path).is_ok()
    }

    pub fn local_wifi_ip() -> String {
        std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| {
                s.connect("192.0.2.1:80")?;
                s.local_addr()
            })
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "127.0.0.1".to_string())
    }

    pub fn device_model_name() -> String {
        std::env::var("HOSTNAME")
            .or_else(|_| std::env::var("COMPUTERNAME"))
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Desktop".to_string())
    }

    pub fn set_multicast_lock(_held: bool) {}

    pub fn sync_low_space_monitor(_enabled: bool) {}
}

#[cfg(not(target_os = "android"))]
pub use desktop_fallback::*;

fn read_process_ram_bytes() -> u64 {
    #[cfg(unix)]
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:")
                && let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok())
            {
                return kb.saturating_mul(1024);
            }
        }
    }
    0
}

fn apk_zip_icon_fallback(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let mut scored: Vec<(i32, usize)> = Vec::new();
    let max_entries = archive.len().min(800);
    for idx in 0..max_entries {
        let Ok(entry) = archive.by_index(idx) else {
            continue;
        };
        let name = entry.name().to_ascii_lowercase();
        if entry.is_dir() || entry.size() == 0 || entry.size() > 2 * 1024 * 1024 {
            continue;
        }
        if !(name.ends_with(".png") || name.ends_with(".webp")) {
            continue;
        }
        let fname = name.rsplit('/').next().unwrap_or("");
        let in_res = name.starts_with("res/") || !name.contains('/');
        if !in_res {
            continue;
        }
        let mut score = 0i32;
        if fname.contains("ic_launcher") {
            score += 100;
        } else if fname.contains("launcher") {
            score += 80;
        } else if fname.contains("app_icon") || fname == "icon.png" || fname == "icon.webp" {
            score += 65;
        } else if fname.contains("icon") {
            score += 35;
        } else {
            continue;
        }
        if name.contains("xxxhdpi") {
            score += 40;
        } else if name.contains("xxhdpi") {
            score += 32;
        } else if name.contains("xhdpi") {
            score += 24;
        } else if name.contains("hdpi") {
            score += 16;
        } else if name.contains("mdpi") {
            score += 8;
        }
        if fname.contains("foreground") || fname.contains("background") || fname.contains("monochrome") {
            score -= 50;
        }
        if fname.contains("round") {
            score -= 5;
        }
        scored.push((score, idx));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, idx) in scored.into_iter().take(4) {
        let Ok(entry) = archive.by_index(idx) else {
            continue;
        };
        let mut buf = Vec::with_capacity(entry.size().min(2 * 1024 * 1024) as usize);
        if entry.take(2 * 1024 * 1024).read_to_end(&mut buf).is_ok()
            && let Ok(img) = image::load_from_memory(&buf)
        {
            let rgba = img.thumbnail(96, 96).to_rgba8();
            return Some((rgba.width(), rgba.height(), rgba.into_raw()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn fallback_decodes_apk_zip_icon_and_ram() {
        let ram = ram_stats();
        assert!(ram.total > 0);
        assert!(ram.app_rss > 0);

        let apk_path = std::env::temp_dir().join(format!("dp_movil_apk_{}.apk", std::process::id()));
        {
            let file = std::fs::File::create(&apk_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("res/mipmap-xxxhdpi/ic_launcher.png", opts).unwrap();
            let img = image::DynamicImage::new_rgba8(128, 128);
            let mut png_bytes = std::io::Cursor::new(Vec::new());
            img.write_to(&mut png_bytes, image::ImageFormat::Png).unwrap();
            zw.write_all(&png_bytes.into_inner()).unwrap();
            zw.finish().unwrap();
        }
        let decoded = load_apk_icon_rgba(&apk_path);
        let _ = std::fs::remove_file(&apk_path);
        assert_eq!(decoded.map(|(w, h, _)| (w, h)), Some((96, 96)));
    }
}
