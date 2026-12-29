package dev.mugi.browser.update

import com.google.gson.JsonObject
import com.google.gson.JsonParser

/** Pure release/version logic, unit-testable without Android runtime. */
internal data class SemVer(val major: Long, val minor: Long, val patch: Long, val pre: String = "") : Comparable<SemVer> {
    override fun compareTo(other: SemVer): Int {
        if (major != other.major) return major.compareTo(other.major)
        if (minor != other.minor) return minor.compareTo(other.minor)
        if (patch != other.patch) return patch.compareTo(other.patch)
        if (pre == other.pre) return 0
        if (pre.isEmpty()) return 1 // release > prerelease
        if (other.pre.isEmpty()) return -1
        val a = pre.split('.')
        val b = other.pre.split('.')
        for (i in 0 until maxOf(a.size, b.size)) {
            if (i !in a.indices) return -1
            if (i !in b.indices) return 1
            val ai = a[i].toLongOrNull()
            val bi = b[i].toLongOrNull()
            val cmp = when {
                ai != null && bi != null -> ai.compareTo(bi)
                ai != null -> -1 // numeric identifiers have lower precedence than alphanumeric
                bi != null -> 1
                else -> a[i].compareTo(b[i])
            }
            if (cmp != 0) return cmp
        }
        return 0
    }

    companion object {
        private val STABLE = Regex("^(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)$")
        private val FULL = Regex("^(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)(?:-([0-9A-Za-z.-]+))?$")

        fun parseStable(text: String): SemVer? {
            val m = STABLE.matchEntire(text.trim()) ?: return null
            return SemVer(m.groupValues[1].toLong(), m.groupValues[2].toLong(), m.groupValues[3].toLong())
        }

        fun parse(text: String): SemVer? {
            val m = FULL.matchEntire(text.trim()) ?: return null
            return SemVer(m.groupValues[1].toLong(), m.groupValues[2].toLong(), m.groupValues[3].toLong(), m.groupValues[4])
        }

        /** Only accept the dedicated Android tag namespace, e.g. android-v0.1.0. */
        fun fromAndroidTag(tag: String): SemVer? {
            if (!tag.startsWith("android-v")) return null
            return parseStable(tag.removePrefix("android-v"))
        }

        /** Strip `-dev` suffix from versionName for base-version comparison. */
        fun local(versionName: String): SemVer {
            val v = versionName.trim().removeSuffix("-dev")
            return parse(v) ?: SemVer(0, 0, 0)
        }
    }
}

internal data class RemoteAsset(
    val name: String,
    val size: Long,
    val sha256: String?, // hex if provided by GitHub asset digest
    val url: String, // validated canonical github.com URL
)

internal data class AndroidRelease(
    val tag: String,
    val version: SemVer,
    val notes: String,
    val pageUrl: String,
    val assets: List<RemoteAsset>,
) {
    val apkAssets: List<RemoteAsset> get() = assets.filter { it.name.endsWith(".apk") }

    /** Pick the best APK for the device's ordered ABI list, then universal. */
    fun bestApk(supportedAbis: List<String>): RemoteAsset? {
        val byAbi = mapOf(
            "arm64-v8a" to "arm64-v8a",
            "armeabi-v7a" to "armeabi-v7a",
            "x86_64" to "x86_64",
            "x86" to "x86",
        )
        for (abi in supportedAbis) {
            val suffix = byAbi[abi] ?: continue
            assets.firstOrNull { it.name == "Mugi-v${versionText()}-android-$suffix.apk" }?.let { return it }
        }
        val universal = assets.firstOrNull { it.name == "Mugi-v${versionText()}-android-universal.apk" }
        if (universal != null) return universal
        // If only one APK was published, still allow it when it is universal-named.
        return apkAssets.singleOrNull()?.takeIf { "universal" in it.name }
    }

    fun versionText(): String = "${version.major}.${version.minor}.${version.patch}"

    /** Expected SHA256SUMS entry for [assetName] inside checksum asset text. */
    fun checksumFrom(text: String, assetName: String): String? {
        for (line in text.lineSequence()) {
            val trimmed = line.trim()
            // Format: "<64 hex>  filename" or "<64 hex> *filename"
            val parts = trimmed.split(Regex("\\s+"), limit = 2)
            if (parts.size == 2) {
                val hash = parts[0].lowercase()
                val file = parts[1].removePrefix("*").trim()
                if (hash.length == 64 && hash.all { it.isDigit() || it in 'a'..'f' } && file == assetName) return hash
            }
        }
        return null
    }

    companion object {
        const val OWNER_REPO = "WEP-56/Mugi"
        private val ASSET_NAME = Regex("^Mugi-v(\\d+\\.\\d+\\.\\d+)-android-([a-z0-9_\\-]+)\\.apk$")

        fun pageUrl(tag: String) = "https://github.com/$OWNER_REPO/releases/tag/$tag"

        /** Never trust arbitrary URLs from a response; pin host/repo/tag/path. */
        private fun canonicalAssetUrl(raw: String?, tag: String, assetName: String): String? {
            val expected = "https://github.com/$OWNER_REPO/releases/download/$tag/$assetName"
            return if (raw == expected) expected else null
        }

        /** Parse GitHub releases list JSON; filter strictly to android-v* stable releases with Android APKs. */
        fun fromReleasesJson(json: String, localVersion: String): AndroidRelease? {
            val array = try {
                JsonParser.parseString(json).asJsonArray
            } catch (_: Exception) {
                return null
            }
            val local = SemVer.local(localVersion)
            var best: AndroidRelease? = null
            for (el in array) {
                if (!el.isJsonObject) continue
                val obj = el.asJsonObject
                if (obj.optBool("draft") || obj.optBool("prerelease")) continue
                val tag = obj.optString("tag_name") ?: continue
                val version = SemVer.fromAndroidTag(tag) ?: continue
                val assets = mutableListOf<RemoteAsset>()
                val arr = obj.get("assets")?.takeIf { it.isJsonArray }?.asJsonArray
                if (arr != null) {
                    for (ae in arr) {
                        if (!ae.isJsonObject) continue
                        val ao = ae.asJsonObject
                        val name = ao.optString("name") ?: continue
                        val url = canonicalAssetUrl(ao.optString("browser_download_url"), tag, name) ?: continue
                        val size = ao.optLong("size") ?: 0L
                        if (size <= 0L || size > 500L * 1024 * 1024) continue
                        val digest = ao.optString("digest")?.removePrefix("sha256:")?.lowercase()
                            ?.takeIf { it.length == 64 && it.all { c -> c.isDigit() || c in 'a'..'f' } }
                        assets += RemoteAsset(name, size, digest, url)
                    }
                }
                val release = AndroidRelease(
                    tag = tag,
                    version = version,
                    notes = (obj.optString("body") ?: "").take(20000),
                    pageUrl = pageUrl(tag),
                    assets = assets,
                )
                val hasMatchingApk = release.apkAssets.any { asset ->
                    val m = ASSET_NAME.matchEntire(asset.name) ?: return@any false
                    m.groupValues[1] == release.versionText()
                }
                if (!hasMatchingApk) continue
                if (best == null || version > best!!.version) best = release
            }
            return best
        }
    }
}

/** Compare local vs latest release; null release => Failed, handled by caller. */
internal sealed interface UpdateStatus {
    data object Idle : UpdateStatus
    data object Checking : UpdateStatus
    data object UpToDate : UpdateStatus
    data class Available(val release: AndroidRelease, val apk: RemoteAsset) : UpdateStatus
    data class Failed(val message: String) : UpdateStatus
}

internal fun isNewer(release: AndroidRelease, localVersionName: String): Boolean =
    release.version > SemVer.local(localVersionName)

private fun JsonObject.optBool(key: String): Boolean = get(key)?.takeIf { it.isJsonPrimitive }?.asBoolean ?: false
private fun JsonObject.optString(key: String): String? = get(key)?.takeIf { it.isJsonPrimitive && !it.isJsonNull }?.asString
private fun JsonObject.optLong(key: String): Long? = get(key)?.takeIf { it.isJsonPrimitive }?.asLong
