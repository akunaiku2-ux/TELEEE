package io.github.akunaiku2ux.teleee

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * EN/ID resource parity (UI-HC-16): identical keys and printf placeholders.
 * Runs on the JVM from the module directory; no Android runtime needed.
 */
class StringsParityTest {

    private fun parse(path: String): Map<String, String> {
        val file = listOf(File(path), File("app/$path"), File("../$path"), File("app-android/app/$path"))
            .firstOrNull { it.exists() }
        assertTrue("missing resource file: $path", file != null)
        val text = file!!.readText()
        val strings = Regex("""<string name="([^"]+)">(.*?)</string>""", RegexOption.DOT_MATCHES_ALL)
            .findAll(text).associate { it.groupValues[1] to it.groupValues[2] }
        val plurals = Regex("""<plurals name="([^"]+)">(.*?)</plurals>""", RegexOption.DOT_MATCHES_ALL)
            .findAll(text).associate { match ->
                "plurals:" + match.groupValues[1] to match.groupValues[2]
            }
        return strings + plurals
    }

    private fun placeholders(value: String): List<String> =
        Regex("""%(\d+)\$""").findAll(value).map { it.groupValues[1] }.toList()

    @Test
    fun englishAndIndonesianResourcesAreIdenticalInShape() {
        val en = parse("src/main/res/values/strings.xml")
        val id = parse("src/main/res/values-in/strings.xml")
        assertEquals("EN keys must equal ID keys", en.keys, id.keys)
        en.forEach { (key, enValue) ->
            assertEquals("placeholder mismatch for $key", placeholders(enValue), placeholders(id.getValue(key)))
        }
        assertTrue(en.containsKey("app_name"))
    }
}
