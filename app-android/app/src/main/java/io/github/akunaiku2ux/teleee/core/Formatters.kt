package io.github.akunaiku2ux.teleee.core

import java.net.URI
import java.util.Locale

/** Pure formatting/validation helpers. JVM-unit-testable (BAB 17). */
object Formatters {

    /** Binary units, one decimal when useful: "512 B", "1.5 MiB". */
    fun formatBytes(bytes: Long): String {
        if (bytes < 0L) return "0 B"
        val units = arrayOf("B", "KiB", "MiB", "GiB", "TiB", "PiB")
        var value = bytes.toDouble()
        var unit = 0
        while (value >= 1024.0 && unit < units.lastIndex) {
            value /= 1024.0
            unit++
        }
        return if (unit == 0) {
            "${bytes} B"
        } else {
            String.format(Locale.US, "%.1f %s", value, units[unit])
        }
    }

    /** "mm:ss" or "h:mm:ss" for media/transfer durations. */
    fun formatDurationMs(ms: Long): String {
        if (ms <= 0L) return "0:00"
        val totalSeconds = ms / 1_000L
        val hours = totalSeconds / 3_600L
        val minutes = (totalSeconds % 3_600L) / 60L
        val seconds = totalSeconds % 60L
        return if (hours > 0L) {
            String.format(Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
        } else {
            String.format(Locale.US, "%d:%02d", minutes, seconds)
        }
    }

    /**
     * Middle truncation that keeps the file extension visible (BAB 6.3).
     * Example: middleTruncate("very-long-report-final.pdf", 12) -> "very…t.pdf"-style head/tail.
     */
    fun middleTruncate(name: String, maxChars: Int): String {
        if (maxChars < 4 || name.length <= maxChars) return name
        val ext = name.substringAfterLast('.', missingDelimiterValue = "")
        val suffix = if (ext.isEmpty()) "" else ".$ext"
        val budget = maxChars - suffix.length - 1 // one ellipsis char
        if (budget < 2) return name.take(maxChars)
        val head = budget * 2 / 3
        val tail = budget - head
        val body = name.removeSuffix(suffix)
        return body.take(head) + "…" + body.takeLast(tail) + suffix
    }
}

object Validators {
    private val apiIdRegex = Regex("^\\d{5,12}$")
    private val apiHashRegex = Regex("^[0-9a-fA-F]{32}$")
    private val phoneRegex = Regex("^\\+\\d{7,15}$")
    private val codeRegex = Regex("^\\d{4,8}$")

    fun isValidApiId(raw: String): Boolean = apiIdRegex.matches(raw.trim())

    fun isValidApiHash(raw: String): Boolean = apiHashRegex.matches(raw.trim())

    /** Strips spaces/dashes/parentheses; keeps a single leading '+'. */
    fun normalizePhone(raw: String): String {
        val trimmed = raw.trim()
        val digits = trimmed.filter { it.isDigit() }
        return if (trimmed.startsWith("+")) "+$digits" else digits
    }

    fun isValidPhone(raw: String): Boolean = phoneRegex.matches(normalizePhone(raw))

    fun isValidLoginCode(raw: String): Boolean = codeRegex.matches(raw.trim())

    /**
     * True for loopback/private literal hosts. The downloader rejects these
     * (SSRF guard, BAB 11.3); DNS names are resolved by the engine, not here.
     */
    fun isLocalOrPrivateHost(url: String): Boolean {
        val host = runCatching { URI(url.trim()).host?.lowercase(Locale.US) }.getOrNull()
            ?: return false
        if (host == "localhost" || host == "127.0.0.1" || host == "0.0.0.0" || host == "::1") {
            return true
        }
        if (host.startsWith("10.") || host.startsWith("192.168.") || host.startsWith("127.")) {
            return true
        }
        if (host.startsWith("172.")) {
            val second = host.split('.').getOrNull(1)?.toIntOrNull()
            if (second != null && second in 16..31) return true
        }
        return false
    }
}
