package dev.mugi.browser.update

import org.junit.Assert.*
import org.junit.Test

class UpdateLogicTest {
    private fun releaseJson(tag: String, pre: Boolean = false, draft: Boolean = false, versionInAsset: String? = "0.2.0") = """
        {"tag_name":"$tag","prerelease":$pre,"draft":$draft,"body":"## 更新内容\n- 新功能","assets":[
          {"name":"Mugi-v${versionInAsset ?: "0.2.0"}-android-universal.apk","size":12000000,
           "digest":"sha256:${"a".repeat(64)}",
           "browser_download_url":"https://github.com/WEP-56/Mugi/releases/download/$tag/Mugi-v${versionInAsset ?: "0.2.0"}-android-universal.apk"},
          {"name":"Mugi-v${versionInAsset ?: "0.2.0"}-android-arm64-v8a.apk","size":11000000,
           "browser_download_url":"https://github.com/WEP-56/Mugi/releases/download/$tag/Mugi-v${versionInAsset ?: "0.2.0"}-android-arm64-v8a.apk"},
          {"name":"SHA256SUMS.txt","size":200,
           "browser_download_url":"https://github.com/WEP-56/Mugi/releases/download/$tag/SHA256SUMS.txt"},
          {"name":"Mugi-v0.6.2-windows-x64-Setup.exe","size":36000000,
           "browser_download_url":"https://github.com/WEP-56/Mugi/releases/download/$tag/Mugi-v0.6.2-windows-x64-Setup.exe"}
        ]}
    """.trimIndent()

    @Test fun semanticVersionOrdering() {
        assertTrue(SemVer.local("0.10.0") > SemVer.local("0.9.9"))
        assertTrue(SemVer.local("1.0.0") > SemVer.local("1.0.0-rc.1"))
        assertTrue(SemVer.parse("1.0.0-alpha.2")!! < SemVer.parse("1.0.0-alpha.10")!!)
        assertTrue(SemVer.parse("1.0.0-alpha")!! < SemVer.parse("1.0.0-alpha.1")!!)
        assertEquals(SemVer.local("0.1.0"), SemVer.local("0.1.0-dev"))
        assertNull(SemVer.fromAndroidTag("v0.2.0"))
        assertNull(SemVer.fromAndroidTag("android-v0.2"))
        assertEquals(SemVer(0, 2, 0), SemVer.fromAndroidTag("android-v0.2.0"))
    }

    @Test fun ignoresWindowsDraftPrereleaseAndInvalidTags() {
        val json = """[${releaseJson("v0.9.0", versionInAsset = "0.9.0")},${releaseJson("android-v0.3.0-rc.1", versionInAsset = "0.3.0-rc.1")},${releaseJson("android-v0.2.0", pre = true)},${releaseJson("android-v0.2.0", draft = true)},${releaseJson("android-v0.1.1", versionInAsset = "0.9.9")}]"""
        assertNull(AndroidRelease.fromReleasesJson(json, "0.1.0"))
        val mixed = """[${releaseJson("v9.0.0", versionInAsset = "9.0.0")},${releaseJson("android-v0.2.0")}]"""
        val best = AndroidRelease.fromReleasesJson(mixed, "0.1.0")!!
        assertEquals("android-v0.2.0", best.tag)
        assertTrue(isNewer(best, "0.1.0"))
        assertFalse(isNewer(best, "0.2.0"))
        assertFalse(isNewer(best, "0.3.0"))
    }

    @Test fun picksAbiThenUniversalAndRejectsTamperedUrls() {
        val tampered = """
        [{"tag_name":"android-v0.2.0","prerelease":false,"draft":false,"body":"notes","assets":[
          {"name":"Mugi-v0.2.0-android-universal.apk","size":1000,"browser_download_url":"https://evil.example/x.apk"},
          {"name":"Mugi-v0.2.0-android-arm64-v8a.apk","size":1000,"browser_download_url":"https://github.com/WEP-56/Mugi/releases/download/android-v0.2.0/Mugi-v0.2.0-android-arm64-v8a.apk"}
        ]}]"""
        val r = AndroidRelease.fromReleasesJson(tampered, "0.1.0")!!
        assertEquals(1, r.apkAssets.size)
        assertEquals("Mugi-v0.2.0-android-arm64-v8a.apk", r.bestApk(listOf("arm64-v8a"))!!.name)
        assertNull(r.bestApk(listOf("x86_64")))
    }

    @Test fun parsesSha256SumsStrictly() {
        val sums = "${"b".repeat(64)}  Mugi-v0.2.0-android-universal.apk\n${"c".repeat(64)} *Mugi-v0.2.0-android-x86_64.apk\n"
        assertEquals("b".repeat(64), AndroidRelease("android-v0.2.0", SemVer(0, 2, 0), "", "", emptyList()).checksumFrom(sums, "Mugi-v0.2.0-android-universal.apk"))
        assertEquals("c".repeat(64), AndroidRelease("android-v0.2.0", SemVer(0, 2, 0), "", "", emptyList()).checksumFrom(sums, "Mugi-v0.2.0-android-x86_64.apk"))
        assertNull(AndroidRelease("android-v0.2.0", SemVer(0, 2, 0), "", "", emptyList()).checksumFrom(sums, "../evil.apk"))
    }

    @Test fun parsesAtomTags() {
        val xml = """<feed><entry><id>tag:github.com,2008:Repository/1/android-v0.2.0</id></entry><entry><id>tag:github.com,2008:Repository/1/v0.6.1</id></entry></feed>"""
        assertEquals(listOf("android-v0.2.0", "v0.6.1"), AtomReleases.parse(xml))
    }
}
