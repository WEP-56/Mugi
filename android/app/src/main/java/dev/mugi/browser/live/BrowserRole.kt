package dev.mugi.browser.live

import android.app.role.RoleManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings

internal object BrowserRole {
    fun isDefault(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val rm = context.getSystemService(RoleManager::class.java)
            return rm?.isRoleAvailable(RoleManager.ROLE_BROWSER) == true && rm.isRoleHeld(RoleManager.ROLE_BROWSER)
        }
        @Suppress("DEPRECATION")
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("http://www.example.com"))
        val resolved = context.packageManager.resolveActivity(intent, 0)
        return resolved?.activityInfo?.packageName == context.packageName
    }

    /** Returns an intent to request the default browser role or open the system browser settings. */
    fun requestIntent(context: Context): Intent {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val rm = context.getSystemService(RoleManager::class.java)
            if (rm != null && rm.isRoleAvailable(RoleManager.ROLE_BROWSER) && !rm.isRoleHeld(RoleManager.ROLE_BROWSER)) {
                return runCatching { rm.createRequestRoleIntent(RoleManager.ROLE_BROWSER) }.getOrNull()
                    ?: fallbackSettings()
            }
        }
        return fallbackSettings()
    }

    private fun fallbackSettings(): Intent = Intent("android.settings.MANAGE_DEFAULT_APPS_SETTINGS")
}

/** Validate external links coming from system Intents. Pure logic for unit tests. */
internal object ExternalLinks {
    fun fromViewData(data: String?): String? = data?.let { Addresses.webUrl(it) }

    /** Extract up to [limit] distinct http(s) URLs from shared plain text or HTML snippets. */
    fun fromSharedText(text: String?, limit: Int = 5): List<String> {
        if (text.isNullOrBlank()) return emptyList()
        val normalized = text.replace("&amp;", "&")
        val regex = Regex("""https?://[^\s<>"'（）()【】\[\]，。；！？]+""")
        val out = LinkedHashSet<String>()
        for (match in regex.findAll(normalized)) {
            val cleaned = match.value.trimEnd('.', ',', ';', '!', '?', ')', ']', '}', '"', '\'')
            Addresses.webUrl(cleaned)?.let { out += it }
            if (out.size >= limit) break
        }
        if (out.isEmpty()) {
            text.trim().split(Regex("\\s+")).firstOrNull()?.let { first ->
                Addresses.webUrl(first)?.let { out += it }
            }
        }
        return out.toList()
    }
}
