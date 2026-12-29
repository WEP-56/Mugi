package dev.mugi.browser.mock

import dev.mugi.browser.contract.*

internal object Catalog {
    private val sites = linkedMapOf(
        "Forma" to Page("forma.site", "A house in quiet dialogue", dark = false),
        "Index" to Page("index.design", "A platform for contemporary graphic culture", dark = false),
        "Ark" to Page("arkmag.jp", "The architecture of everyday life", dark = false),
        "Alpes" to Page("alpes.photo", "High places in monochrome", dark = false),
        "Glyph" to Page("glyph.type", "Letters, seen slowly", dark = false),
        "Tide" to Page("tide.report", "High water at one o’clock", dark = false),
        "夜航" to Page("yehang.cc", "灯熄以后，船还在走", dark = true),
        "Half Moon" to Page("halfmoon.photo", "Seven days old, one exposure", dark = true),
    )
    private val byUrl = sites.values.associateBy(Page::url)

    fun page(url: String): Page = byUrl[url] ?: when {
        url == START -> Page(url, "新标签页", "搜索")
        url.startsWith("search:") -> Page(url, url.substringAfter(':'), url.substringAfter(':'))
        else -> Page(url, url)
    }

    fun resolve(input: String): String? {
        val q = input.trim().replace(Regex("(?i)^https?://"), "").removeSuffix("/")
        if (q.isBlank()) return null
        sites.entries.find { it.key.equals(q, true) || it.value.url.equals(q, true) }
            ?.let { return it.value.url }
        return if (q.matches(Regex("""[^\s]+\.[^\s.]{2,}"""))) q else "search:$q"
    }

    fun suggestions(input: String) = sites.filter { (name, page) ->
        "$name ${page.url} ${page.title}".contains(input.trim(), ignoreCase = true)
    }.values.toList()

    fun seed(now: Long): BrowserState {
        var id = 0L
        fun space(key: Long, emoji: String, name: String, vararg urls: String): Space {
            val tabs = urls.map { Tab(++id, page(it), previous = if (id == 1L) page("search:house") else null) }
            return Space(key, emoji, name, tabs, tabs.map(Tab::id))
        }
        val history = listOf("forma.site", "index.design", "arkmag.jp", "search:concrete house",
            "alpes.photo", "glyph.type", "yehang.cc", "halfmoon.photo", "tide.report")
        val minutes = listOf(4, 38, 120, 180, 1560, 1740, 4200, 4260, 9000)
        return BrowserState(
            spaces = listOf(
                space(101, "😋", "日常", "forma.site", "index.design", "arkmag.jp", "alpes.photo",
                    "tide.report", "glyph.type", "halfmoon.photo", "yehang.cc", "search:moon", "search:type"),
                space(102, "🧑‍💻", "工作", "glyph.type", "tide.report", "index.design"),
                space(103, "🌙", "夜读", "yehang.cc", "halfmoon.photo"),
            ),
            spaceId = 101,
            history = history.mapIndexed { i, url -> Visit(page(url), now - minutes[i] * 60_000L) },
            bookmarks = listOf("forma.site", "alpes.photo", "yehang.cc", "index.design", "glyph.type").map(::page),
        )
    }
}
