package dev.mugi.browser.ui

import com.google.gson.Gson
import com.google.gson.annotations.SerializedName
import java.io.Reader
import java.net.URI

internal data class CardDesign(
    val name: String,
    val artwork: String,
    val domains: List<String>,
    val foreground: String,
    val secondary: String,
    @SerializedName("url_prefixes") val prefixes: List<String>? = null,
)

/** Match complete host labels, with more specific services taking priority. */
internal class CardCatalog(designs: List<CardDesign>) {
    private val domains = buildMap {
        for (design in designs) for (domain in design.domains) put(domain.lowercase(), design)
    }
    private val paths = designs.flatMap { design ->
        design.prefixes.orEmpty().map { URI(it) to design }
    }.sortedByDescending { it.first.rawPath.length }

    fun find(url: String): CardDesign? {
        val host = cardHost(url)
        if (host.isEmpty()) return null
        for ((prefix, design) in paths) {
            if (host != prefix.host) continue
            val path = URI(url).rawPath.orEmpty()
            if (path == prefix.rawPath || path.startsWith(prefix.rawPath + "/")) return design
        }
        var domain = host
        while ('.' in domain) {
            domains[domain]?.let { return it }
            domain = domain.substringAfter('.')
        }
        return null
    }

    companion object {
        fun read(reader: Reader): CardCatalog =
            CardCatalog(Gson().fromJson(reader, Array<CardDesign>::class.java).toList())
    }
}
