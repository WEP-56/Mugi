package dev.mugi.browser.live

import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.START
import java.net.IDN
import java.net.URI
import java.net.URLEncoder

internal fun appSchemeAllowed(scheme: String?, targeted: Boolean) = when (scheme?.lowercase()) {
    null, "", "file", "content", "about", "data", "blob", "javascript", "intent",
    "android-app", "android.resource", "chrome", "chrome-native", "mugi" -> false
    "http", "https" -> targeted
    else -> true
}

internal object Addresses {
    val home = Page(START, "新标签页", "搜索")
    private val scheme = Regex("^[a-zA-Z][a-zA-Z0-9+.-]*:")
    private val hostPort = Regex("^[^/:\\s]+:[0-9]+(?:[/?#].*)?$")

    fun webUrl(input: String): String? = runCatching {
        val uri = URI(input)
        require(uri.scheme.equals("https", true) || uri.scheme.equals("http", true))
        val authority = requireNotNull(uri.rawAuthority)
        require('@' !in authority && '%' !in authority)
        val ascii = if (authority.startsWith("[")) authority else {
            val name = authority.substringBefore(':')
            IDN.toASCII(name, IDN.USE_STD3_ASCII_RULES) + authority.removePrefix(name)
        }
        val normalized = URI(uri.scheme.lowercase() + "://" + ascii + input.substringAfter("://").removePrefix(authority))
        require(!normalized.host.isNullOrBlank() && normalized.port in -1..65535)
        normalized.toASCIIString()
    }.getOrNull()

    fun resolve(input: String, engine: String): String? {
        val value = input.trim()
        if (value.isEmpty()) return null
        if (scheme.containsMatchIn(value) && !hostPort.matches(value)) return webUrl(value)
        val host = value.substringBefore('/').substringBefore('?').substringBefore('#')
        if (!value.any { it.isWhitespace() } && ('.' in host || host.startsWith('[') ||
                host.substringBefore(':') == "localhost" || hostPort.matches(value))) {
            return webUrl("https://$value")
        }
        val base = when (engine) {
            "Bing" -> "https://www.bing.com/search?q="
            "DuckDuckGo" -> "https://duckduckgo.com/?q="
            "百度" -> "https://www.baidu.com/s?wd="
            else -> "https://www.google.com/search?q="
        }
        return base + URLEncoder.encode(value, "UTF-8")
    }

    fun page(url: String, title: String? = null): Page {
        if (url == START) return home
        val uri = URI(url)
        val label = (if (uri.scheme == "http") "http://" else "") + uri.rawAuthority
        return Page(url, title?.trim()?.take(300)?.takeIf { it.isNotEmpty() } ?: label, label)
    }
}
