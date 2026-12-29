package dev.mugi.browser.migrate

import dev.mugi.browser.contract.Page
import dev.mugi.browser.contract.Visit
import org.junit.Assert.*
import org.junit.Test
import java.io.ByteArrayInputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import java.io.ByteArrayOutputStream

class MigrationParserTest {
    private fun parse(name: String, content: String, eb: List<Page> = emptyList(), eh: List<Visit> = emptyList()) =
        MigrationParser.parseFile(name, { ByteArrayInputStream(content.toByteArray(Charsets.UTF_8)) }, eb, eh)

    @Test fun netscapeBookmarkHtmlWithFoldersAndEntities() {
        val html = """
            <!DOCTYPE NETSCAPE-Bookmark-file-1>
            <TITLE>Bookmarks</TITLE>
            <H1>Bookmarks</H1>
            <DL><p>
                <DT><H3 ADD_DATE="1700000000">技术</H3>
                <DL><p>
                    <DT><A HREF="https://github.com/WEP-56/Mugi" ADD_DATE="1700000100">Mugi &amp; GitHub</A>
                    <DT><A HREF="https://example.com/path?a=1&amp;b=2" ADD_DATE="1700000200">Example</A>
                    <DT><A HREF="javascript:alert(1)">Bad</A>
                </DL><p>
            </DL>
        """.trimIndent()
        val p = parse("bookmarks.html", html)
        assertEquals(2, p.bookmarks.size)
        assertEquals(1, p.invalidSkipped)
        assertEquals("Mugi & GitHub", p.bookmarks[0].title)
        assertEquals("https://example.com/path?a=1&b=2", p.bookmarks[1].url)
        assertEquals(1700000100000L, p.bookmarks[0].atMillis)
    }

    @Test fun deduplicatesAgainstExistingBookmarksAndNormalizesTrailingSlash() {
        val html = """<DL><DT><A HREF="https://github.com/">One</A><DT><A HREF="https://github.com">Two</A></DL>"""
        val p = parse("bm.html", html, eb = listOf(Page("https://github.com", "GH")))
        assertTrue(p.bookmarks.isEmpty())
        assertEquals(2, p.duplicatesSkipped)
    }

    @Test fun googleTakeoutHistoryJsonPreservesTimestampsAndTitles() {
        val json = """
            {"Browser History":[
              {"title":"Page A","url":"https://a.test/one","time_usec":1700000000123456},
              {"title":"Page A later","url":"https://a.test/one","time_usec":1700000500000000},
              {"title":"Page B","url":"https://b.test/","time_usec":1700000400000000}
            ]}
        """.trimIndent()
        val p = parse("BrowserHistory.json", json)
        assertTrue(p.bookmarks.isEmpty())
        assertEquals(2, p.history.size)
        assertEquals("Page A later", p.history[0].title)
        assertEquals(1700000500000L, p.history[0].atMillis)
    }

    @Test fun chromeBookmarksJsonTreeAndFirefoxBackupJson() {
        val chrome = """
            {"roots":{"bookmark_bar":{"children":[{"type":"url","name":"GitHub","url":"https://github.com"},{"type":"folder","name":"Sub","children":[{"type":"url","name":"Figma","url":"https://figma.com"}]}]}}}
        """.trimIndent()
        val p1 = parse("Bookmarks.json", chrome)
        assertEquals(listOf("GitHub", "Figma"), p1.bookmarks.map { it.title })

        val ff = """{"type":"text/x-moz-place-container","title":"root","children":[{"uri":"https://mozilla.org","title":"Mozilla","dateAdded":1700000000000000}]}"""
        val p2 = parse("bookmarks-2026-01-01.json", ff)
        assertEquals("Mozilla", p2.bookmarks.single().title)
        assertEquals(1700000000000L, p2.bookmarks.single().atMillis)
    }

    @Test fun csvWithQuotedCommasAndHeader() {
        val csv = "url,title,visited_at\n\"https://example.com/a?x=1,2\",\"Title, with comma\",2025-01-02 03:04:05\nhttps://b.test,B Title,1700000000\n"
        val p = parse("export.csv", csv)
        assertEquals(2, p.bookmarks.size)
        assertEquals("Title, with comma", p.bookmarks[0].title)
        assertNotNull(p.bookmarks[1].atMillis)
    }

    @Test fun takeoutZipMergesBookmarksAndHistory() {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { z ->
            z.putNextEntry(ZipEntry("Takeout/Chrome/Bookmarks.html"))
            z.write("""<A HREF="https://bm.test">BM</A>""".toByteArray()); z.closeEntry()
            z.putNextEntry(ZipEntry("Takeout/Chrome/History.json"))
            z.write("""{"Browser History":[{"url":"https://hist.test","title":"Hist","time_usec":1700000000000000}]}""".toByteArray()); z.closeEntry()
            z.putNextEntry(ZipEntry("Takeout/Chrome/OtherVideos.mp4"))
            z.write(byteArrayOf(1, 2, 3)); z.closeEntry()
        }
        val p = MigrationParser.parseFile("takeout.zip", { ByteArrayInputStream(out.toByteArray()) }, emptyList(), emptyList())
        assertEquals(1, p.bookmarks.size)
        assertEquals(1, p.history.size)
        assertEquals("BM", p.bookmarks[0].title)
        assertEquals("Hist", p.history[0].title)
    }

    @Test fun corruptJsonThrowsReadableError() {
        val ex = runCatching { parse("broken.json", "{not valid json") }.exceptionOrNull()
        assertTrue(ex is IllegalArgumentException)
    }
}
