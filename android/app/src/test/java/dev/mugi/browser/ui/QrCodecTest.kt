package dev.mugi.browser.ui

import org.junit.Assert.*
import org.junit.Test

class QrCodecTest {
    @Test fun roundTrip() {
        for (value in listOf("https://example.org/path?q=a%20b#news", "你好，Mugi 🍵")) {
            val pixels = QrCodec.encode(value, 512)
            assertEquals(value, QrCodec.decode(pixels, 512, 512))
            for (i in pixels.indices) pixels[i] = pixels[i] xor 0xffffff
            assertEquals(value, QrCodec.decode(pixels, 512, 512))
        }
    }

    @Test fun screenshotWithMargins() {
        val image = IntArray(800 * 1200) { -1 }
        val code = QrCodec.encode("https://example.org/", 360)
        repeat(360) { row -> code.copyInto(image, 800 * (row + 120) + 80, row * 360, (row + 1) * 360) }
        assertEquals("https://example.org/", QrCodec.decode(image, 800, 1200))
    }

    @Test fun blankImage() {
        assertNull(QrCodec.decode(IntArray(128 * 128), 128, 128))
    }
}
