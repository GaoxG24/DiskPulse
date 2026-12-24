package com.diskpulse.app

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.AppOpsManager
import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.app.usage.StorageStatsManager
import android.app.usage.UsageStatsManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.media.ThumbnailUtils
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.os.Process
import android.os.storage.StorageManager
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.provider.Settings
import android.util.Size
import android.webkit.MimeTypeMap
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import com.diskpulse.app.datos.avisos.TareaEspacio
import java.io.ByteArrayOutputStream
import java.io.File
import java.lang.ref.WeakReference
import java.net.Inet4Address
import java.net.NetworkInterface
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

/**
 * Puente sin UI entre el motor Rust (`egui`) y las APIs del SDK Android (permisos, MediaStore, apps, FileProvider).
 */
object AndroidBridge {
    const val REQ_PICK_SHRED = 1006

    private var actRef: WeakReference<Activity>? = null
    @Volatile
    private var appCtx: Context? = null
    private val resumeSeq = AtomicInteger(1)
    private val backSeq = AtomicInteger(0)
    private val canGoBack = AtomicBoolean(false)
    private val pickedShredPaths = mutableListOf<String>()
    private var multicastLock: WifiManager.MulticastLock? = null

    @JvmStatic
    fun setCanGoBack(value: Boolean) {
        canGoBack.set(value)
    }

    @JvmStatic
    fun consumeBackInApp(): Boolean = canGoBack.get()

    @JvmStatic
    fun requestBackNav() {
        backSeq.incrementAndGet()
    }

    @JvmStatic
    fun getBackCounter(): Int = backSeq.get()

    @JvmStatic
    fun attachActivity(activity: Activity) {
        actRef = WeakReference(activity)
        appCtx = activity.applicationContext
    }

    @JvmStatic
    fun bumpResumeCounter() {
        resumeSeq.incrementAndGet()
    }

    @JvmStatic
    fun getResumeCounter(): Int = resumeSeq.get()

    private fun ctx(): Context? = actRef?.get() ?: appCtx

    @JvmStatic
    fun setSystemBarAppearance(darkBackground: Boolean) {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                val ctrl = WindowCompat.getInsetsController(act.window, act.window.decorView)
                ctrl.isAppearanceLightStatusBars = !darkBackground
                ctrl.isAppearanceLightNavigationBars = !darkBackground
            }
        }
    }

    @JvmStatic
    fun getSystemBarInsetsDp(): String {
        val act = actRef?.get() ?: return "0|0|0|0"
        val density = act.resources.displayMetrics.density.coerceAtLeast(1f)
        val root = ViewCompat.getRootWindowInsets(act.window.decorView)
        if (root != null) {
            val ins = root.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            return "${ins.top / density}|${ins.bottom / density}|${ins.left / density}|${ins.right / density}"
        }
        val resId = act.resources.getIdentifier("status_bar_height", "dimen", "android")
        val statusPx = if (resId > 0) act.resources.getDimensionPixelSize(resId) else 0
        val navId = act.resources.getIdentifier("navigation_bar_height", "dimen", "android")
        val navPx = if (navId > 0) act.resources.getDimensionPixelSize(navId) else 0
        return "${statusPx / density}|${navPx / density}|0|0"
    }

    @JvmStatic
    fun getFilesDirPath(): String =
        ctx()?.filesDir?.absolutePath ?: Environment.getExternalStorageDirectory().absolutePath

    @JvmStatic
    fun getInternalRootPath(): String = Environment.getExternalStorageDirectory().absolutePath

    @JvmStatic
    fun getDownloadsPath(): String =
        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath

    @JvmStatic
    fun getSystemLang(): String = Locale.getDefault().language

    @JvmStatic
    fun hasAllFilesAccess(): Boolean {
        val c = ctx() ?: return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            c.checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED &&
                c.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        }
    }

    @JvmStatic
    fun hasMediaAccess(): Boolean {
        val c = ctx() ?: return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            c.checkSelfPermission(Manifest.permission.READ_MEDIA_IMAGES) == PackageManager.PERMISSION_GRANTED &&
                c.checkSelfPermission(Manifest.permission.READ_MEDIA_VIDEO) == PackageManager.PERMISSION_GRANTED &&
                c.checkSelfPermission(Manifest.permission.READ_MEDIA_AUDIO) == PackageManager.PERMISSION_GRANTED
        } else {
            c.checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        }
    }

    @JvmStatic
    @Suppress("DEPRECATION")
    fun hasUsageAccess(): Boolean {
        val c = ctx() ?: return false
        return runCatching {
            val ops = c.getSystemService(AppOpsManager::class.java)
            val m = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                ops.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.packageName)
            } else {
                ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.packageName)
            }
            m == AppOpsManager.MODE_ALLOWED
        }.getOrDefault(false)
    }

    @JvmStatic
    fun hasNotificationsPerm(): Boolean {
        val c = ctx() ?: return false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            c.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            return false
        }
        return NotificationManagerCompat.from(c).areNotificationsEnabled()
    }

    private fun launchFromActivity(act: Activity, intent: Intent) {
        try {
            act.startActivity(intent)
        } catch (_: Throwable) {
            act.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    @JvmStatic
    fun requestStartupRuntimePerms() {
        val act = actRef?.get() ?: return
        val perms = mutableListOf<String>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            perms += Manifest.permission.READ_MEDIA_IMAGES
            perms += Manifest.permission.READ_MEDIA_VIDEO
            perms += Manifest.permission.READ_MEDIA_AUDIO
            perms += Manifest.permission.POST_NOTIFICATIONS
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            perms += Manifest.permission.READ_EXTERNAL_STORAGE
        } else {
            perms += Manifest.permission.READ_EXTERNAL_STORAGE
            perms += Manifest.permission.WRITE_EXTERNAL_STORAGE
        }
        val missing = perms.filter {
            act.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isNotEmpty()) {
            act.runOnUiThread {
                runCatching {
                    ActivityCompat.requestPermissions(act, missing.toTypedArray(), 1004)
                }
            }
        }
    }

    @JvmStatic
    fun requestAllFilesAccess() {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val uri = Uri.parse("package:${act.packageName}")
                try {
                    launchFromActivity(
                        act,
                        Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, uri),
                    )
                } catch (_: ActivityNotFoundException) {
                    runCatching {
                        launchFromActivity(
                            act,
                            Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
                        )
                    }
                }
            } else {
                ActivityCompat.requestPermissions(
                    act,
                    arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE),
                    1001,
                )
            }
        }
    }

    @JvmStatic
    fun requestMediaPerms() {
        val act = actRef?.get() ?: return
        val perms = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            arrayOf(
                Manifest.permission.READ_MEDIA_IMAGES,
                Manifest.permission.READ_MEDIA_VIDEO,
                Manifest.permission.READ_MEDIA_AUDIO,
            )
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        } else {
            arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE)
        }
        act.runOnUiThread { ActivityCompat.requestPermissions(act, perms, 1002) }
    }

    @JvmStatic
    fun requestUsageAccess() {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                launchFromActivity(
                    act,
                    Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS, Uri.parse("package:${act.packageName}")),
                )
            }.onFailure {
                runCatching {
                    launchFromActivity(act, Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS))
                }
            }
        }
    }

    @JvmStatic
    fun requestAppDetailsSettings() {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                launchFromActivity(
                    act,
                    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${act.packageName}")),
                )
            }
        }
    }

    @JvmStatic
    fun requestNotificationsPerm() {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                act.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
            ) {
                ActivityCompat.requestPermissions(act, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1003)
            } else {
                runCatching {
                    launchFromActivity(
                        act,
                        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE, act.packageName),
                    )
                }
            }
        }
    }

    @JvmStatic
    fun getInternalStorageStats(): String {
        val c = ctx()
        if (c != null) {
            val res = runCatching {
                val st = c.getSystemService(StorageStatsManager::class.java)
                "${st.getTotalBytes(StorageManager.UUID_DEFAULT)}|${st.getFreeBytes(StorageManager.UUID_DEFAULT)}"
            }.getOrNull()
            if (res != null) return res
        }
        val d = Environment.getExternalStorageDirectory()
        return "${d.totalSpace}|${d.usableSpace}"
    }

    @JvmStatic
    fun getCategorySizes(): String {
        val c = ctx() ?: return "0|0|0|0|0|0"
        val img = queryMediaSum(c, MediaStore.Images.Media.EXTERNAL_CONTENT_URI, null, null)
        val vid = queryMediaSum(c, MediaStore.Video.Media.EXTERNAL_CONTENT_URI, null, null)
        val aud = queryMediaSum(c, MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, null, null)

        val filesUri = MediaStore.Files.getContentUri("external")
        val mime = MediaStore.Files.FileColumns.MIME_TYPE
        val docMimes = listOf(
            "application/pdf",
            "application/msword",
            "application/vnd.ms-excel",
            "application/vnd.ms-powerpoint",
            "application/epub+zip",
            "application/rtf",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/vnd.oasis.opendocument.text",
            "application/vnd.oasis.opendocument.spreadsheet",
            "application/vnd.oasis.opendocument.presentation",
        )
        val marks = docMimes.joinToString(",") { "?" }
        val trashPrefix = "${Environment.getExternalStorageDirectory().path}/.DiskPulse/%"
        val docs = queryMediaSum(
            c,
            filesUri,
            "($mime IN ($marks) OR $mime LIKE 'text/%') AND ${MediaStore.MediaColumns.DATA} NOT LIKE ?",
            (docMimes + trashPrefix).toTypedArray(),
        )
        val dlPath = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).path
        val dl = queryMediaSum(c, filesUri, "${MediaStore.MediaColumns.DATA} LIKE ?", arrayOf("$dlPath/%"))

        var appsTotal = -1L
        if (hasUsageAccess()) {
            appsTotal = runCatching {
                val st = c.getSystemService(StorageStatsManager::class.java)
                val yo = Process.myUserHandle()
                c.packageManager.getInstalledApplications(0).sumOf { a ->
                    runCatching {
                        val s = st.queryStatsForPackage(StorageManager.UUID_DEFAULT, a.packageName, yo)
                        s.appBytes + s.dataBytes
                    }.getOrDefault(0L)
                }
            }.getOrDefault(-1L)
        }
        return "$img|$vid|$aud|$docs|$dl|$appsTotal"
    }

    private fun queryMediaSum(c: Context, uri: Uri, sel: String?, args: Array<String>?): Long {
        var total = 0L
        val rootPrefix = "${Environment.getExternalStorageDirectory().path}/%"
        val colData = MediaStore.MediaColumns.DATA
        val where = if (sel == null) "$colData LIKE ?" else "($sel) AND $colData LIKE ?"
        val values = (args.orEmpty().toList() + rootPrefix).toTypedArray()
        runCatching {
            c.contentResolver.query(uri, arrayOf(MediaStore.MediaColumns.SIZE), where, values, null)?.use { cur ->
                while (cur.moveToNext()) total += cur.getLong(0)
            }
        }
        return total
    }

    @JvmStatic
    fun listExtraVolumes(): String {
        val c = ctx() ?: return ""
        val legible = setOf(Environment.MEDIA_MOUNTED, Environment.MEDIA_MOUNTED_READ_ONLY)
        val sb = StringBuilder()
        runCatching {
            val sm = c.getSystemService(StorageManager::class.java)
            val entries: List<Pair<File, String>> = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                sm.storageVolumes
                    .filter { !it.isPrimary && it.state in legible }
                    .mapNotNull { v -> v.directory?.let { it to v.getDescription(c) } }
            } else {
                c.getExternalFilesDirs(null).filterNotNull().drop(1).mapNotNull { d ->
                    val v = sm.getStorageVolume(d) ?: return@mapNotNull null
                    File(d.path.substringBefore("/Android/")) to v.getDescription(c)
                }
            }
            for ((f, label) in entries) {
                val safeLabel = label.replace('\t', ' ').replace('\n', ' ')
                sb.append("${f.absolutePath}\t$safeLabel\t${f.totalSpace}\t${f.usableSpace}\n")
            }
        }
        return sb.toString()
    }

    @JvmStatic
    fun listInstalledApps(): String {
        val c = ctx() ?: return ""
        if (!hasUsageAccess()) return "ERR:NO_USAGE"
        val pm = c.packageManager
        val st = c.getSystemService(StorageStatsManager::class.java)
        val um = c.getSystemService(UsageStatsManager::class.java)
        val yo = Process.myUserHandle()
        val now = System.currentTimeMillis()
        val dayMs = 24L * 60 * 60 * 1000
        val since = now - 3L * 365 * dayMs
        val lastUsed = HashMap<String, Long>()
        runCatching {
            for (iv in listOf(
                UsageStatsManager.INTERVAL_DAILY,
                UsageStatsManager.INTERVAL_WEEKLY,
                UsageStatsManager.INTERVAL_MONTHLY,
                UsageStatsManager.INTERVAL_YEARLY,
            )) {
                um.queryUsageStats(iv, since, now).orEmpty().forEach { u ->
                    var t = u.lastTimeUsed
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) t = maxOf(t, u.lastTimeVisible)
                    if (t > dayMs && t > (lastUsed[u.packageName] ?: 0L)) lastUsed[u.packageName] = t
                }
            }
        }

        val sb = StringBuilder()
        for (a in pm.getInstalledApplications(0)) {
            runCatching {
                val s = st.queryStatsForPackage(StorageManager.UUID_DEFAULT, a.packageName, yo)
                val label = pm.getApplicationLabel(a).toString().replace('\t', ' ').replace('\n', ' ')
                val extCache = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) s.externalCacheBytes else -1L
                val installed = runCatching { pm.getPackageInfo(a.packageName, 0).firstInstallTime }.getOrDefault(0L)
                val isSys = if (a.flags and ApplicationInfo.FLAG_SYSTEM != 0) 1 else 0
                val launchable = if (pm.getLaunchIntentForPackage(a.packageName) != null) 1 else 0
                val lu = lastUsed[a.packageName] ?: 0L
                sb.append("${a.packageName}\t$label\t${s.appBytes}\t${s.dataBytes}\t${s.cacheBytes}\t$extCache\t$lu\t$installed\t$isSys\t$launchable\n")
            }
        }
        return sb.toString()
    }

    @JvmStatic
    fun queryIndexedFiles(): String {
        val c = ctx() ?: return ""
        val sb = StringBuilder()
        val uri = MediaStore.Files.getContentUri("external")
        val cols = arrayOf(
            MediaStore.MediaColumns.DATA,
            MediaStore.MediaColumns.SIZE,
            MediaStore.MediaColumns.DATE_MODIFIED,
        )
        runCatching {
            c.contentResolver.query(
                uri,
                cols,
                "${MediaStore.MediaColumns.SIZE} > 0",
                null,
                "${MediaStore.MediaColumns.SIZE} DESC",
            )?.use { cur ->
                while (cur.moveToNext()) {
                    val path = cur.getString(0) ?: continue
                    val size = cur.getLong(1)
                    val mtime = cur.getLong(2) * 1000L
                    sb.append(path.replace('\t', ' ').replace('\n', ' '))
                        .append('\t')
                        .append(size)
                        .append('\t')
                        .append(mtime)
                        .append('\n')
                }
            }
        }
        return sb.toString()
    }

    @JvmStatic
    fun getAppIconPng(pkg: String): ByteArray? {
        val c = ctx() ?: return null
        return runCatching {
            val drawable = c.packageManager.getApplicationIcon(pkg)
            val sz = 72
            val bmp = Bitmap.createBitmap(sz, sz, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bmp)
            drawable.setBounds(0, 0, sz, sz)
            drawable.draw(canvas)
            val out = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.PNG, 90, out)
            bmp.recycle()
            out.toByteArray()
        }.getOrNull()
    }

    @JvmStatic
    fun getApkIconPng(path: String): ByteArray? {
        val c = ctx() ?: return null
        val f = File(path)
        if (!f.exists() || !f.isFile) return null
        return runCatching {
            val pm = c.packageManager
            @Suppress("DEPRECATION")
            val pkgInfo = pm.getPackageArchiveInfo(path, 0) ?: return null
            val appInfo = pkgInfo.applicationInfo ?: return null
            appInfo.sourceDir = path
            appInfo.publicSourceDir = path
            val drawable = appInfo.loadIcon(pm)
            val sz = 96
            val bmp = Bitmap.createBitmap(sz, sz, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bmp)
            drawable.setBounds(0, 0, sz, sz)
            drawable.draw(canvas)
            val out = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.PNG, 92, out)
            bmp.recycle()
            out.toByteArray()
        }.getOrNull()
    }

    @JvmStatic
    fun getRamStats(): String {
        val c = ctx() ?: return "0|0"
        return runCatching {
            val am = c.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
                ?: return "0|0"
            val mi = ActivityManager.MemoryInfo()
            am.getMemoryInfo(mi)
            "${mi.totalMem}|${mi.availMem}"
        }.getOrElse { "0|0" }
    }

    @JvmStatic
    @Suppress("DEPRECATION")
    fun getMediaThumbPng(path: String, isVideo: Boolean, maxDim: Int): ByteArray? {
        val file = File(path)
        if (!file.exists()) return null
        val dim = maxDim.coerceIn(64, 512)
        return runCatching {
            val bmp: Bitmap? = if (isVideo) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ThumbnailUtils.createVideoThumbnail(file, Size(dim, dim), null)
                } else {
                    ThumbnailUtils.createVideoThumbnail(path, MediaStore.Video.Thumbnails.MINI_KIND)
                }
            } else {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    ThumbnailUtils.createImageThumbnail(file, Size(dim, dim), null)
                } else {
                    val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeFile(path, opts)
                    var sample = 1
                    while ((opts.outWidth / sample) > dim * 2 && (opts.outHeight / sample) > dim * 2) {
                        sample *= 2
                    }
                    BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
                }
            }
            if (bmp == null) return null
            val out = ByteArrayOutputStream()
            bmp.compress(Bitmap.CompressFormat.PNG, 88, out)
            bmp.recycle()
            out.toByteArray()
        }.getOrNull()
    }

    @JvmStatic
    fun launchPickFilesForShred() {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                }
                act.startActivityForResult(intent, REQ_PICK_SHRED)
            }
        }
    }

    @JvmStatic
    fun handlePickedShredResult(c: Context, data: Intent?) {
        if (data == null) return
        val uris = mutableListOf<Uri>()
        data.clipData?.let { clip ->
            for (i in 0 until clip.itemCount) {
                clip.getItemAt(i).uri?.let { uris.add(it) }
            }
        }
        if (uris.isEmpty()) {
            data.data?.let { uris.add(it) }
        }
        val resolved = mutableListOf<String>()
        for (uri in uris) {
            resolveDocumentPath(c, uri)?.let { resolved.add(it) }
        }
        if (resolved.isNotEmpty()) {
            synchronized(pickedShredPaths) {
                pickedShredPaths.addAll(resolved)
            }
        }
    }

    @JvmStatic
    fun takePickedShredPaths(): String {
        synchronized(pickedShredPaths) {
            if (pickedShredPaths.isEmpty()) return ""
            val joined = pickedShredPaths.joinToString("\n")
            pickedShredPaths.clear()
            return joined
        }
    }

    private fun resolveDocumentPath(c: Context, uri: Uri): String? {
        if (uri.scheme == "file") return uri.path
        runCatching {
            if (DocumentsContract.isDocumentUri(c, uri)) {
                val docId = DocumentsContract.getDocumentId(uri)
                if (uri.authority == "com.android.externalstorage.documents") {
                    val parts = docId.split(":")
                    if (parts.size >= 2 && parts[0].equals("primary", ignoreCase = true)) {
                        return "${Environment.getExternalStorageDirectory().absolutePath}/${parts[1]}"
                    }
                } else if (uri.authority == "com.android.providers.media.documents") {
                    val parts = docId.split(":")
                    if (parts.size >= 2) {
                        val contentUri = when (parts[0]) {
                            "image" -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI
                            "video" -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI
                            "audio" -> MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
                            else -> null
                        }
                        if (contentUri != null) {
                            c.contentResolver.query(
                                contentUri,
                                arrayOf(MediaStore.MediaColumns.DATA),
                                "${MediaStore.MediaColumns._ID}=?",
                                arrayOf(parts[1]),
                                null,
                            )?.use { cur ->
                                if (cur.moveToFirst()) {
                                    val p = cur.getString(0)
                                    if (!p.isNullOrBlank()) return p
                                }
                            }
                        }
                    }
                }
            }
        }
        runCatching {
            c.contentResolver.query(uri, arrayOf(MediaStore.MediaColumns.DATA), null, null, null)?.use { cur ->
                if (cur.moveToFirst()) {
                    val p = cur.getString(0)
                    if (!p.isNullOrBlank()) return p
                }
            }
        }
        return null
    }

    @JvmStatic
    @Suppress("DEPRECATION")
    fun launchClearAppCache(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return false
        val act = actRef?.get() ?: return false
        return runCatching {
            act.runOnUiThread {
                runCatching {
                    act.startActivityForResult(Intent(StorageManager.ACTION_CLEAR_APP_CACHE), 1005)
                }
            }
            true
        }.getOrDefault(false)
    }

    @JvmStatic
    fun openAppInfo(pkg: String) {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                act.startActivity(
                    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$pkg"))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }
        }
    }

    @JvmStatic
    fun uninstallApp(pkg: String) {
        val act = actRef?.get() ?: return
        act.runOnUiThread {
            runCatching {
                act.startActivity(
                    Intent(Intent.ACTION_DELETE, Uri.parse("package:$pkg"))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }
        }
    }

    @JvmStatic
    fun openFileWithApp(path: String): Boolean {
        val c = ctx() ?: return false
        val file = File(path)
        if (!file.exists()) return false
        return runCatching {
            val uri = FileProvider.getUriForFile(c, "${c.packageName}.fp", file)
            val ext = file.extension.lowercase()
            val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "*/*"
            val intent = Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, mime)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            c.startActivity(intent)
            true
        }.getOrDefault(false)
    }

    @JvmStatic
    fun getLocalWifiIp(): String {
        return runCatching {
            val ifaces = NetworkInterface.getNetworkInterfaces()
            while (ifaces.hasMoreElements()) {
                val nif = ifaces.nextElement()
                if (!nif.isUp || nif.isLoopback) continue
                val addrs = nif.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        return addr.hostAddress ?: ""
                    }
                }
            }
            ""
        }.getOrDefault("")
    }

    @JvmStatic
    fun getDeviceModelName(): String {
        val brand = Build.MANUFACTURER.orEmpty().trim()
        val model = Build.MODEL.orEmpty().trim()
        val raw = if (model.lowercase().startsWith(brand.lowercase())) model else "$brand $model".trim()
        return if (raw.isNotBlank()) raw else "Android"
    }

    @JvmStatic
    @Synchronized
    fun setMulticastLock(held: Boolean) {
        val c = ctx() ?: return
        runCatching {
            if (held) {
                if (multicastLock == null) {
                    val wm = c.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                    multicastLock = wm?.createMulticastLock("diskpulse_lan")?.apply {
                        setReferenceCounted(false)
                    }
                }
                if (multicastLock?.isHeld == false) {
                    multicastLock?.acquire()
                }
            } else {
                if (multicastLock?.isHeld == true) {
                    multicastLock?.release()
                }
            }
        }
    }

    @JvmStatic
    fun syncLowSpaceMonitor(enabled: Boolean) {
        val c = ctx() ?: return
        runCatching {
            val js = c.getSystemService(JobScheduler::class.java)
            if (!enabled) {
                js.cancel(7)
                NotificationManagerCompat.from(c).cancel(7)
            } else if (js.getPendingJob(7) == null) {
                js.schedule(
                    JobInfo.Builder(7, ComponentName(c, TareaEspacio::class.java))
                        .setPeriodic(24L * 60 * 60 * 1000)
                        .setPersisted(true)
                        .build(),
                )
            }
        }
    }
}
