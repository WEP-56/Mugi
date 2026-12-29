package dev.mugi.browser.migrate

import com.google.gson.JsonElement
import com.google.gson.JsonParser
import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.Visit
import dev.mugi.browser.live.Addresses
import java.io.InputStream
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone
import java.util.zip.ZipInputStream

data class ParsedItem(
    val url: String,
    val title: String,
    val atMillis: Long?,
)

enum class SourceKind { BOOKMARK, HISTORY, MIXED }

data class ImportPreview(
    val fileName: String,
    val bookmarks: List<ParsedItem>,
    val history: List<ParsedItem>,
    val duplicatesSkipped: Int,
    val invalidSkipped: Int,
) {
    val totalNew: Int get() = bookmarks.size + history.size
    val isEmpty: Boolean get() = bookmarks.isEmpty() && history.isEmpty()
}

internal data class RawItem(val url: String, val title: String?, val atMillis: Long?)

/**
 * Pure parsers for browser exports. Never touches files directly; caller supplies bounded streams/bytes.
 * Supports:
 *  - Netscape Bookmark HTML (Chrome/Edge/Firefox desktop & Google Takeout Bookmarks.html)
 *  - Google Takeout Chrome History JSON ("Browser History" + time_usec) and History.html fallback
 *  - Chrome Bookmarks JSON ("roots" tree with date_added WebKit timestamps)
 *  - Firefox JSON bookmark backups (recursive tree with uri/title/dateAdded in usec)
 *  - Generic JSON arrays of {url, title|name, ...}
 *  - CSV with header (url/title/time variants)
 *  - Plain text URL lists
 *  - Takeout ZIP archives (bounded streaming to prevent zip bombs)
 */
object MigrationParser {
    private const val MAX_ITEMS_PER_KIND = 20000
    private const val MAX_ENTRY_BYTES = 32L * 1024 * 1024
    private const val MAX_ZIP_TOTAL_BYTES = 128L * 1024 * 1024
    private const val CHROME_EPOCH_OFFSET_MS = 11_644_473_600_000L

    fun parseFile(fileName: String, open: () -> InputStream, existingBookmarks: List<Page>, existingHistory: List<Visit>): ImportPreview {
        val lower = fileName.lowercase()
        if (lower.endsWith(".zip") || lower.endsWith(".takeout")) {
            return parseZip(fileName, open(), existingBookmarks, existingHistory)
        }
        val bytes = open().use { it.readBounded(MAX_ENTRY_BYTES) }
        return parseBytes(fileName, bytes, existingBookmarks, existingHistory)
    }

    private fun parseZip(fileName: String, input: InputStream, existingBookmarks: List<Page>, existingHistory: List<Visit>): ImportPreview {
        val rawBookmarks = mutableListOf<RawItem>()
        val rawHistory = mutableListOf<RawItem>()
        var invalid = 0
        var extraDups = 0
        var total = 0L
        var count = 0
        ZipInputStream(input.buffered()).use { zip ->
            var entry = zip.nextEntry
            while (entry != null) {
                if (entry.isDirectory || entry.name.startsWith("__MACOSX/")) {
                    zip.closeEntry()
                    entry = zip.nextEntry
                    continue
                }
                if (++count > 600) throw IllegalArgumentException("压缩包内文件过多")
                val name = entry.name.lowercase()
                val extOk = name.endsWith(".html") || name.endsWith(".htm") || name.endsWith(".json") || name.endsWith(".csv")
                val nameHint = name.contains("chrome") || name.contains("bookmark") || name.contains("history") || name.contains("favorites")
                if (!extOk || !nameHint) {
                    zip.closeEntry()
                    entry = zip.nextEntry
                    continue
                }
                val bytes = zip.readBounded(MAX_ENTRY_BYTES)
                total += bytes.size
                if (total > MAX_ZIP_TOTAL_BYTES) throw IllegalArgumentException("压缩包解压后过大")
                val parsed = runCatching { parseBytes(entry.name.substringAfterLast('/'), bytes, emptyList(), emptyList()) }.getOrNull()
                if (parsed != null) {
                    rawBookmarks += parsed.bookmarks.map { RawItem(it.url, it.title, it.atMillis) }
                    rawHistory += parsed.history.map { RawItem(it.url, it.title, it.atMillis) }
                    invalid += parsed.invalidSkipped
                    extraDups += parsed.duplicatesSkipped
                } else {
                    invalid++
                }
                zip.closeEntry()
                entry = zip.nextEntry
            }
        }
        val (b, h, d, inv) = mergeAndDedup(rawBookmarks, rawHistory, existingBookmarks, existingHistory, invalid)
        return ImportPreview(fileName, b, h, d + extraDups, inv)
    }

    private fun parseBytes(fileName: String, bytes: ByteArray, existingBookmarks: List<Page>, existingHistory: List<Visit>): ImportPreview {
        // Strip UTF-8 BOM if present
        val text = String(bytes, Charsets.UTF_8).removePrefix("\uFEFF")
        val trimmed = text.trimStart()
        val lower = fileName.lowercase()
        val rawB = mutableListOf<RawItem>()
        val rawH = mutableListOf<RawItem>()
        var invalid = 0

        val looksHtml = trimmed.startsWith("<") || "<a " in text.take(4096).lowercase()
        val looksJson = trimmed.startsWith("{") || trimmed.startsWith("[")

        when {
            looksHtml || lower.endsWith(".html") || lower.endsWith(".htm") -> {
                for (p in parseHtml(text)) {
                    val u = Addresses.webUrl(p.url)
                    if (u == null) { invalid++; continue }
                    val folderHint = p.folder?.lowercase().orEmpty()
                    val isHistory = folderHint.contains("history") || folderHint.contains("历史")
                    val target = if (isHistory) rawH else rawB
                    target += RawItem(u, p.title, p.atMillis)
                }
            }
            looksJson || lower.endsWith(".json") -> {
                try {
                    val root = JsonParser.parseString(text)
                    extractJson(root, null, rawB, rawH)
                    // Validate URLs
                    val cleanB = rawB.filter { Addresses.webUrl(it.url) != null }.map { it.copy(url = Addresses.webUrl(it.url)!!) }
                    val cleanH = rawH.filter { Addresses.webUrl(it.url) != null }.map { it.copy(url = Addresses.webUrl(it.url)!!) }
                    invalid += (rawB.size - cleanB.size) + (rawH.size - cleanH.size)
                    val (b, h, d, inv) = mergeAndDedup(cleanB, cleanH, existingBookmarks, existingHistory, invalid)
                    return ImportPreview(fileName, b, h, d, inv)
                } catch (_: Exception) {
                    throw IllegalArgumentException("JSON 文件已损坏或格式不受支持")
                }
            }
            lower.endsWith(".csv") || looksLikeCsvHeader(text.lineSequence().firstOrNull().orEmpty()) -> {
                rawB += parseCsv(text)
                val valid = rawB.mapNotNull { r -> Addresses.webUrl(r.url)?.let { r.copy(url = it) } }
                invalid += rawB.size - valid.size
                val (b, h, d, inv) = mergeAndDedup(valid, emptyList(), existingBookmarks, existingHistory, invalid)
                return ImportPreview(fileName, b, h, d, inv)
            }
            else -> {
                val re = Regex("""https?://[^\s<>"']+""")
                for (m in re.findAll(text)) {
                    val u = Addresses.webUrl(m.value.trimEnd(')', ',', '.', '"'))
                    if (u != null) rawB += RawItem(u, null, null) else invalid++
                }
            }
        }
        val (b, h, d, inv) = mergeAndDedup(rawB, rawH, existingBookmarks, existingHistory, invalid)
        return ImportPreview(fileName, b, h, d, inv)
    }

    private fun mergeAndDedup(
        rawB: List<RawItem>,
        rawH: List<RawItem>,
        existingBookmarks: List<Page>,
        existingHistory: List<Visit>,
        invalid: Int,
    ): Quadruple {
        val existingB = existingBookmarks.map { normalizeKey(it.url) }.toHashSet()
        val seenB = HashSet<String>()
        val outB = ArrayList<ParsedItem>()
        var dups = 0
        for (r in rawB) {
            val u = Addresses.webUrl(r.url) ?: continue
            val key = normalizeKey(u)
            if (key in existingB || !seenB.add(key)) { dups++; continue }
            if (outB.size >= MAX_ITEMS_PER_KIND) break
            val title = cleanTitle(r.title, u)
            outB += ParsedItem(u, title, r.atMillis)
        }

        val existingH = existingHistory.associate { normalizeKey(it.page.url) to it.atMillis }
        val bestH = LinkedHashMap<String, Pair<String, Long>>()
        for (r in rawH) {
            val u = Addresses.webUrl(r.url) ?: continue
            val key = normalizeKey(u)
            val ts = (r.atMillis ?: 0L).coerceIn(0L, System.currentTimeMillis() + 86_400_000L)
            val prev = bestH[key]
            if (prev == null || ts >= prev.second) bestH[key] = cleanTitle(r.title, u) to ts
        }
        val outH = ArrayList<ParsedItem>()
        for ((key, pair) in bestH.entries.sortedByDescending { it.value.second }) {
            val u = bestUrlFromHistory(rawH, key)
            if (u == null) continue
            val ts = pair.second.takeIf { it > 0 } ?: 0L
            val prior = existingH[key]
            if (prior != null && prior >= ts && ts != 0L) { dups++; continue }
            if (outH.size >= MAX_ITEMS_PER_KIND) break
            outH += ParsedItem(u, pair.first, if (ts > 0) ts else null)
        }
        return Quadruple(outB, outH, dups, invalid)
    }

    private fun bestUrlFromHistory(rawH: List<RawItem>, key: String): String? =
        rawH.firstOrNull { Addresses.webUrl(it.url)?.let(::normalizeKey) == key }?.let { Addresses.webUrl(it.url) }

    private data class Quadruple(val b: List<ParsedItem>, val h: List<ParsedItem>, val d: Int, val i: Int)

    private fun normalizeKey(url: String): String {
        val u = url.trim()
        return if (u.length > 1 && u.endsWith("/") && '?' !in u && '#' !in u) u.dropLast(1) else u
    }

    private fun cleanTitle(title: String?, url: String): String =
        title?.replace(Regex("\\s+"), " ")?.trim()?.take(300)?.takeIf { it.isNotEmpty() } ?: Addresses.page(url).title

    // ---------------- HTML (Netscape Bookmark + Google History HTML) ----------------

    private data class HtmlLink(val url: String, val title: String, val atMillis: Long?, val folder: String?)

    private val tagRe = Regex("<[^>]+>")
    private val hrefDateRe = Regex("""add_date\s*=\s*"?(\d+)"?""", RegexOption.IGNORE_CASE)

    private fun parseHtml(html: String): List<HtmlLink> {
        val clean = html
            .replace(Regex("<script\\b.*?</script\\s*>", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL)), "")
            .replace(Regex("<style\\b.*?</style\\s*>", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL)), "")
        val result = ArrayList<HtmlLink>()
        val folderStack = ArrayDeque<String>()

        // Walk through H3 folder headers and A links in document order.
        val tokenRe = Regex("""(<h3\b[^>]*>.*?</h3\s*>|<a\s+[^>]*>.*?</a\s*>)""", setOf(RegexOption.IGNORE_CASE, RegexOption.DOT_MATCHES_ALL))
        for (m in tokenRe.findAll(clean)) {
            val chunk = m.value
            when {
                chunk.startsWith("<h3", ignoreCase = true) -> {
                    val inner = decodeEntities(chunk.replace(tagRe, "")).trim().take(200)
                    // Handle nested folders loosely via DL boundary before H3
                    val before = clean.substring(maxOf(0, m.range.first - 600), m.range.first)
                    val openDls = Regex("<dl\\b[^>]*>", RegexOption.IGNORE_CASE).findAll(before).count()
                    val closeDls = Regex("</dl\\s*>", RegexOption.IGNORE_CASE).findAll(before).count()
                    val depth = (openDls - closeDls).coerceAtLeast(1)
                    while (folderStack.size >= depth) folderStack.removeLast()
                    folderStack.addLast(inner)
                }
                else -> {
                    val openTag = chunk.substringBefore('>')
                    val hrefMatch = Regex("""href\s*=\s*("([^"]*)"|'([^']*)'|([^\s>]+))""", RegexOption.IGNORE_CASE).find(openTag) ?: continue
                    val href = decodeEntities(hrefMatch.groupValues.drop(2).firstOrNull { it.isNotEmpty() } ?: hrefMatch.groupValues[1])
                    val label = decodeEntities(chunk.substringAfter('>').substringBeforeLast("</")).trim()
                    val dateMatch = hrefDateRe.find(openTag)
                    var at: Long? = dateMatch?.groupValues?.get(1)?.toLongOrNull()?.let(::unixSecondsToMillis)
                    // Google Takeout History.html often uses <a ...>title</a> <span>date</span> or data attributes
                    if (at == null) {
                        val after = clean.substring(m.range.last + 1, minOf(clean.length, m.range.last + 160))
                        val span = Regex("""(\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}(:\d{2})?)""").find(after)?.groupValues?.get(1)
                        at = span?.let(::parseDateString)
                    }
                    result += HtmlLink(href, label, at, folderStack.lastOrNull())
                }
            }
        }
        return result
    }

    private fun unixSecondsToMillis(value: Long): Long? {
        // Chrome internal timestamps are microseconds since 1601; unix seconds are ~1.6e9.
        return when {
            value > 100_000_000_000_000L -> (value / 1000L) - CHROME_EPOCH_OFFSET_MS
            value > 10_000_000_000L -> value / 1000L // milliseconds
            value in 1_000_000L..10_000_000_000L -> value * 1000L
            else -> null
        }
    }

    private fun decodeEntities(raw: String): String {
        val s = raw.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'")
            .replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">")
            .replace("&nbsp;", " ").replace("&ensp;", " ").replace("&emsp;", " ")
        return Regex("&#(x[0-9a-fA-F]+|\\d+);").replace(s) { m ->
            val code = if (m.groupValues[1].startsWith("x")) m.groupValues[1].drop(1).toIntOrNull(16) else m.groupValues[1].toIntOrNull()
            code?.let { runCatching { Character.toChars(it).concatToString() }.getOrNull() } ?: ""
        }
    }

    // ---------------- JSON ----------------

    private fun extractJson(root: JsonElement, inheritedHint: String?, rawB: MutableList<RawItem>, rawH: MutableList<RawItem>) {
        if (root.isJsonNull) return
        if (root.isJsonArray) {
            for (el in root.asJsonArray) extractJson(el, inheritedHint, rawB, rawH)
            return
        }
        if (!root.isJsonObject) return
        val obj = root.asJsonObject

        // Google Takeout BrowserHistory.json: {"Browser History": [...]}
        val bh = obj.get("Browser History")
        if (bh != null && bh.isJsonArray) {
            for (el in bh.asJsonArray) if (el.isJsonObject) extractJson(el, "history", rawB, rawH)
        }

        // Chrome Bookmarks.json tree: {"roots": {...}}
        val roots = obj.get("roots")
        if (roots != null && roots.isJsonObject) {
            val objRoots = roots.asJsonObject
            for ((key, value) in objRoots.entrySet()) extractJson(value, "bookmark", rawB, rawH)
            return
        }

        // Firefox JSON backup node: {"uri":..., "title":..., "typeCode": 1|2, "children":[...], "dateAdded": usec}
        if (obj.has("uri") && obj.get("uri").isJsonPrimitive) {
            val uri = obj.get("uri").asString
            val title = obj.optText("title") ?: obj.optText("name")
            val at = obj.optLong("lastModified") ?: obj.optLong("dateAdded")?.let { it / 1000 }
            rawB += RawItem(uri, title, at)
            if (obj.has("children") && obj.get("children").isJsonArray) {
                for (c in obj.getAsJsonArray("children")) extractJson(c, "bookmark", rawB, rawH)
            }
            return
        }

        val url = obj.optText("url") ?: obj.optText("URL") ?: obj.optText("link") ?: obj.optText("href")
        if (url != null) {
            val title = obj.optText("title") ?: obj.optText("name")
            val at = extractTime(obj)
            val hint = inheritedHint ?: ""
            if (hint == "history" || obj.has("time_usec") || obj.has("visit_time") || obj.has("last_visit_time") || obj.has("visitedAt") || obj.has("lastVisitTime")) {
                rawH += RawItem(url, title, at)
            } else {
                rawB += RawItem(url, title, at)
            }
            return
        }

        // Generic children array for Chrome Bookmarks nodes
        val children = obj.get("children")
        if (children != null && children.isJsonArray) {
            for (c in children.asJsonArray) extractJson(c, "bookmark", rawB, rawH)
            return
        }

        // Generic object wrapper like {"bookmarks": [...], "history": [...]} or {"items": [...]}
        for ((key, value) in obj.entrySet()) {
            if (value.isJsonArray || value.isJsonObject) {
                val k = key.lowercase()
                val childHint = when {
                    k.contains("history") -> "history"
                    k.contains("bookmark") || k == "items" || k == "children" || k == "data" -> "bookmark"
                    else -> inheritedHint
                }
                extractJson(value, childHint, rawB, rawH)
            }
        }
    }

    private fun extractTime(obj: com.google.gson.JsonObject): Long? {
        // Takeout time_usec (microseconds since epoch)
        obj.optLong("time_usec")?.let { return it / 1000 }
        obj.optLong("timeUsec")?.let { return it / 1000 }
        for (key in listOf("visit_time", "last_visit_time", "lastVisitTime", "visitedAt", "visitTime", "date_added", "dateAdded", "timestamp", "time", "date", "created_at", "createdAt")) {
            val el = obj.get(key) ?: continue
            if (!el.isJsonPrimitive) continue
            val prim = el.asJsonPrimitive
            if (prim.isNumber) {
                val n = prim.asLong
                unixSecondsToMillis(n)?.let { return it }
                if (n > 100_000_000_000_000L) return n / 1000 - CHROME_EPOCH_OFFSET_MS
            }
            val s = prim.asString?.trim().orEmpty()
            if (s.toLongOrNull() != null) unixSecondsToMillis(s.toLong())?.let { return it }
            parseDateString(s)?.let { return it }
        }
        return null
    }

    private fun parseDateString(s: String): Long? {
        if (s.isBlank()) return null
        val patterns = listOf(
            "yyyy-MM-dd HH:mm:ss.SSS", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd HH:mm",
            "yyyy-MM-dd'T'HH:mm:ss.SSSXXX", "yyyy-MM-dd'T'HH:mm:ssXXX", "yyyy-MM-dd'T'HH:mm:ss'Z'",
            "yyyy/MM/dd HH:mm:ss", "MM/dd/yyyy HH:mm:ss", "MMM dd, yyyy",
        )
        for (p in patterns) {
            try {
                val sdf = SimpleDateFormat(p, Locale.US)
                sdf.isLenient = false
                if (p.endsWith("'Z'")) sdf.timeZone = TimeZone.getTimeZone("UTC")
                sdf.parse(s)?.time?.let { return it }
            } catch (_: Exception) { /* try next */ }
        }
        return runCatching { java.time.Instant.parse(s).toEpochMilli() }.getOrNull()
    }

    // ---------------- CSV ----------------

    private fun looksLikeCsvHeader(line: String): Boolean {
        val l = line.lowercase()
        return (l.contains("url") || l.contains("网址") || l.contains("链接")) && l.contains(",")
    }

    private fun parseCsv(text: String): List<RawItem> {
        val rows = parseCsvRows(text)
        if (rows.isEmpty()) return emptyList()
        val header = rows.first().map { it.trim().lowercase() }
        fun idx(vararg names: String) = names.mapNotNull { n -> header.indexOfFirst { it == n || it.contains(n) }.takeIf { it >= 0 } }.firstOrNull()
        val urlIdx = idx("url", "网址", "链接", "href") ?: return emptyList()
        val titleIdx = idx("title", "name", "标题", "名称", "书签名称")
        val timeIdx = idx("time", "date", "timestamp", "visited", "时间", "日期")
        return rows.drop(1).mapNotNull { row ->
            val u = row.getOrNull(urlIdx)?.trim().orEmpty()
            if (u.isEmpty()) return@mapNotNull null
            val title = titleIdx?.let { row.getOrNull(it) }?.trim()?.takeIf { it.isNotEmpty() }
            val at = timeIdx?.let { row.getOrNull(it) }?.trim()?.let { raw ->
                raw.toLongOrNull()?.let { v -> unixSecondsToMillis(v) ?: if (v in 1_000_000_000_000..9_999_999_999_999L) v else null }
                    ?: parseDateString(raw)
            }
            RawItem(u, title, at)
        }
    }

    private fun parseCsvRows(text: String): List<List<String>> {
        val rows = ArrayList<List<String>>()
        var row = ArrayList<String>()
        val field = StringBuilder()
        var inQuotes = false
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (inQuotes) {
                if (c == '"') {
                    if (i + 1 < text.length && text[i + 1] == '"') { field.append('"'); i++ } else inQuotes = false
                } else field.append(c)
            } else {
                when (c) {
                    '"' -> inQuotes = true
                    ',' -> { row += field.toString(); field.setLength(0) }
                    '\n' -> { row += field.toString(); field.setLength(0); if (row.any { it.isNotBlank() }) rows += row; row = ArrayList() }
                    '\r' -> Unit
                    else -> field.append(c)
                }
            }
            if (rows.size > MAX_ITEMS_PER_KIND * 2) break
            i++
        }
        if (field.isNotEmpty() || row.isNotEmpty()) {
            row += field.toString()
            if (row.any { it.isNotBlank() }) rows += row
        }
        return rows
    }

    private fun com.google.gson.JsonObject.optText(key: String): String? =
        get(key)?.takeIf { it.isJsonPrimitive && !it.isJsonNull }?.asString?.trim()?.takeIf { it.isNotEmpty() }
    private fun com.google.gson.JsonObject.optLong(key: String): Long? =
        get(key)?.takeIf { it.isJsonPrimitive }?.runCatching { asLong }?.getOrNull()

    private fun InputStream.readBounded(max: Long): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(16 * 1024)
        var total = 0L
        while (true) {
            val n = read(buf)
            if (n < 0) break
            total += n
            if (total > max) throw IllegalArgumentException("文件过大（超过 32 MB）")
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }
}
