package dev.mugi.browser.update

/** Minimal parser for GitHub's /releases.atom tag entries (no external dependency). */
internal object AtomReleases {
    private val entryTag = Regex("<id>tag:[^<]*?/([^/<]+)</id>")

    fun parse(xml: String): List<String> =
        entryTag.findAll(xml).map { it.groupValues[1] }.distinct().toList()
}
