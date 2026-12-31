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
     * True for loopback/private/link-local literal hosts. The downloader
     * rejects these (SSRF guard, BAB 11.3); DNS names are resolved by the
     * engine, not here. Classification is literal-only and best-effort:
     * classic `inet_aton` encodings (single decimal/hex number, octal or
     * hex dotted parts, shortened 1-3 part forms) are decoded before the
     * range check so they cannot smuggle a private address past the guard.
     * Trailing-dot FQDNs, `*.localhost`, `*.local`, IPv6 loopback/ULA/
     * link-local and IPv4-embedded IPv6 forms (mapped, NAT64) are covered.
     * Unparseable URLs and plain DNS names return false here; authoritative
     * resolution-time validation remains the engine's job (G2).
     */
    fun isLocalOrPrivateHost(url: String): Boolean {
        val trimmed = url.trim()
        val uriHost = runCatching { URI(trimmed).host }.getOrNull()
            ?.takeIf { it.isNotBlank() }
        // Some parsers yield no host for exotic literal forms (they treat
        // the authority as registry-based); fall back to a deterministic
        // manual extraction so classification never depends on that quirk
        // (JVM vs Android libcore included).
        val rawHost = uriHost ?: extractAuthorityHost(trimmed) ?: return false
        var host = rawHost.lowercase(Locale.US).trim().trimEnd('.')
        if (host.startsWith("[") && host.endsWith("]")) {
            host = host.substring(1, host.length - 1)
        }
        if (host.isEmpty()) return false
        if (host == "localhost" || host.endsWith(".localhost") || host.endsWith(".local")) {
            return true
        }
        if (host.contains(':')) {
            return isLocalOrPrivateIpv6(host.substringBefore('%'))
        }
        val octets = parseIpv4Lenient(host) ?: return false
        return isNonPublicIpv4(octets)
    }

    /**
     * Manual authority extraction, used only when [URI] exposes no host.
     * Strips scheme, userinfo and port; unwraps bracketed IPv6. Anything
     * ambiguous yields null (not classified local) instead of guessing.
     */
    private fun extractAuthorityHost(url: String): String? {
        var rest = url
        val schemeEnd = rest.indexOf("://")
        if (schemeEnd >= 0) {
            rest = rest.substring(schemeEnd + 3)
        }
        val authorityEnd = rest.indexOfFirst { it == '/' || it == '?' || it == '#' }
        val authority = if (authorityEnd >= 0) rest.substring(0, authorityEnd) else rest
        val hostPort = authority.substringAfterLast('@', authority)
        if (hostPort.startsWith("[")) {
            val close = hostPort.indexOf(']')
            return if (close > 1) hostPort.substring(1, close) else null
        }
        return hostPort.substringBefore(':').ifBlank { null }
    }

    /** Loopback + RFC1918 + link-local (169.254/16) + CGNAT (100.64/10) + 0/8. */
    private fun isNonPublicIpv4(octets: IntArray): Boolean {
        val a = octets[0]
        val b = octets[1]
        return a == 0 ||
            a == 10 ||
            a == 127 ||
            (a == 100 && b in 64..127) ||
            (a == 172 && b in 16..31) ||
            (a == 192 && b == 168) ||
            (a == 169 && b == 254)
    }

    /** Decodes inet_aton forms a.b.c.d / a.b.c / a.b / a (decimal, octal, hex parts). */
    private fun parseIpv4Lenient(host: String): IntArray? {
        val parts = host.split('.')
        if (parts.isEmpty() || parts.size > 4) return null
        val values = LongArray(parts.size)
        for (i in parts.indices) {
            values[i] = parseIpv4Part(parts[i]) ?: return null
        }
        for (i in 0 until values.size - 1) {
            if (values[i] > 255L) return null
        }
        val lastMax = when (values.size) {
            1 -> 0xFFFF_FFFFL
            2 -> 0xFF_FFFFL
            3 -> 0xFFFFL
            else -> 0xFFL
        }
        if (values[values.size - 1] > lastMax) return null
        var addr = 0L
        for (i in 0 until values.size - 1) {
            addr = addr or (values[i] shl (24 - 8 * i))
        }
        addr = addr or values[values.size - 1]
        return intArrayOf(
            ((addr shr 24) and 0xFFL).toInt(),
            ((addr shr 16) and 0xFFL).toInt(),
            ((addr shr 8) and 0xFFL).toInt(),
            (addr and 0xFFL).toInt(),
        )
    }

    private fun parseIpv4Part(part: String): Long? {
        if (part.isEmpty()) return null
        val lower = part.lowercase(Locale.US)
        return when {
            lower.startsWith("0x") ->
                if (lower.length > 2) lower.substring(2).toLongOrNull(16) else null
            lower.all { it in '0'..'9' } ->
                if (lower.length > 1 && lower[0] == '0' && lower.all { it in '0'..'7' }) {
                    lower.toLongOrNull(8)
                } else {
                    lower.toLongOrNull(10)
                }
            else -> null
        }
    }

    /** Strict dotted-quad (decimal) for the IPv4 tail embedded in IPv6 text. */
    private fun parseStrictQuad(text: String): IntArray? {
        val parts = text.split('.')
        if (parts.size != 4) return null
        val out = IntArray(4)
        for (i in parts.indices) {
            val part = parts[i]
            if (part.isEmpty() || part.length > 3 || !part.all { it in '0'..'9' }) return null
            val value = part.toIntOrNull() ?: return null
            if (value > 255) return null
            out[i] = value
        }
        return out
    }

    private fun isLocalOrPrivateIpv6(host: String): Boolean {
        val groups = parseIpv6Groups(host) ?: return false
        if (groups.all { it == 0 }) return true // :: unspecified
        if (groups[0] == 0 && (1..6).all { groups[it] == 0 } && groups[7] == 1) return true // ::1
        val first = groups[0]
        if (first in 0xFC00..0xFDFF) return true // ULA fc00::/7
        if (first in 0xFE80..0xFEBF) return true // link-local fe80::/10
        // IPv4-mapped ::ffff:0:0/96 — classify by the embedded IPv4.
        if ((0..4).all { groups[it] == 0 } && groups[5] == 0xFFFF) {
            return isNonPublicIpv4(embeddedIpv4(groups))
        }
        // NAT64 well-known prefix 64:ff9b::/96 — same embedded check.
        if (first == 0x0064 && groups[1] == 0xFF9B && groups[2] == 0 &&
            groups[3] == 0 && groups[4] == 0 && groups[5] == 0
        ) {
            return isNonPublicIpv4(embeddedIpv4(groups))
        }
        return false
    }

    private fun embeddedIpv4(groups: IntArray): IntArray = intArrayOf(
        (groups[6] shr 8) and 0xFF,
        groups[6] and 0xFF,
        (groups[7] shr 8) and 0xFF,
        groups[7] and 0xFF,
    )

    private fun parseIpv6Groups(host: String): IntArray? {
        var work = host
        var embedded: IntArray? = null
        if (work.contains('.')) {
            val idx = work.lastIndexOf(':')
            if (idx < 0) return null
            val quad = parseStrictQuad(work.substring(idx + 1)) ?: return null
            embedded = intArrayOf((quad[0] shl 8) or quad[1], (quad[2] shl 8) or quad[3])
            work = work.substring(0, idx + 1) + "0:0"
        }
        val sections = work.split("::")
        if (sections.size > 2) return null
        fun parseSection(section: String): List<Int>? {
            if (section.isEmpty()) return emptyList()
            val out = mutableListOf<Int>()
            for (token in section.split(':')) {
                if (token.isEmpty() || token.length > 4) return null
                out.add(token.toIntOrNull(16) ?: return null)
            }
            return out
        }
        val groups: List<Int> = if (sections.size == 2) {
            val left = parseSection(sections[0]) ?: return null
            val right = parseSection(sections[1]) ?: return null
            val missing = 8 - left.size - right.size
            if (missing < 1) return null
            left + List(missing) { 0 } + right
        } else {
            val all = parseSection(work) ?: return null
            if (all.size != 8) return null
            all
        }
        val result = groups.toIntArray()
        if (embedded != null) {
            result[6] = embedded[0]
            result[7] = embedded[1]
        }
        return result
    }
}
