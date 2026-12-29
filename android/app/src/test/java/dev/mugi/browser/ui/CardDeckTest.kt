package dev.mugi.browser.ui

import org.junit.Assert.*
import org.junit.Test
import java.io.File
import com.google.gson.Gson
import javax.xml.parsers.DocumentBuilderFactory

class CardDeckTest {
    private val folder = File("src/main/assets/cards")
    private val manifest = folder.resolve("manifest.json")

    @Test fun artworkCatalogMatchesEveryBundledDomain() {
        val catalog = manifest.reader().use { CardCatalog.read(it) }
        val items = Gson().fromJson(manifest.readText(), Array<CardDesign>::class.java)
        val domains = mutableSetOf<String>()
        val parser = DocumentBuilderFactory.newInstance().newDocumentBuilder()
        assertTrue(items.isNotEmpty())
        for (item in items) {
            val svg = parser.parse(folder.resolve(item.artwork)).documentElement
            assertEquals("0 0 1600 900", svg.getAttribute("viewBox"))
            for (color in listOf(item.foreground, item.secondary)) {
                assertTrue(color.matches(Regex("#[a-fA-F0-9]{6}")))
            }
            for (domain in item.domains) {
                assertTrue("duplicate $domain", domains.add(domain))
                assertEquals(item, catalog.find("https://$domain/"))
            }
        }
    }

    @Test fun servicesAndMapsUseSpecificRoutesOnly() {
        val catalog = manifest.reader().use { CardCatalog.read(it) }
        fun match(url: String) = catalog.find(url)?.name
        assertEquals("GitHub", match("https://docs.github.com/en"))
        assertEquals("YouTube", match("https://youtu.be/test"))
        assertEquals("Gmail", match("https://mail.google.com/mail"))
        assertEquals("Google Maps", match("https://www.google.com/maps?q=park"))
        assertEquals("Google Maps", match("https://google.com/maps/place/"))
        assertEquals("Google", match("https://google.com/maps123"))
        assertEquals("Google", match("https://google.com/search?q=/maps"))
        assertNull(match("https://notgoogle.com/maps"))
        assertNull(match("https://github.com.invalid"))
    }

    @Test fun exactAssetThenParentDomainOnLabelBoundary() {
        val files = setOf("github.com.svg", "github.com.webp", "docs.github.com.webp")
        assertEquals("docs.github.com.webp", cardFile(cardHost("https://Docs.GitHub.com:443/topic"), files))
        assertEquals("github.com.svg", cardFile(cardHost("https://www.github.com/path?a=1"), files))
        assertNull(cardFile("notgithub.com", files))
        assertNull(cardFile("github.com.invalid", files))
        assertNull(cardFile("", files))
    }

    @Test fun stackWrapsWithoutDuplicatingShortDecks() {
        assertEquals(emptyList<Int>(), deckIndices(0, 0))
        assertEquals(listOf(0), deckIndices(1, 0))
        assertEquals(listOf(1, 0), deckIndices(2, 1))
        assertEquals(listOf(12, 0, 1, 2), deckIndices(13, 12))
    }
}
