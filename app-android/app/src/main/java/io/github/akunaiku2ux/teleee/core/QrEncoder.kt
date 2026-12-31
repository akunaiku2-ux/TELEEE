package io.github.akunaiku2ux.teleee.core

import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter

/**
 * Pure QR matrix generation for login challenges. This is a UI-only
 * concern: the challenge payload still comes from the engine (G1) or
 * the debug preview gateway today, but rendering it as a scannable
 * code needs no engine surface at all. Returns null on empty or
 * oversized payloads instead of throwing into composition.
 */
object QrEncoder {
    const val SIZE = 512

    fun encode(payload: String) = try {
        QRCodeWriter().encode(payload, BarcodeFormat.QR_CODE, SIZE, SIZE)
    } catch (e: Exception) {
        null
    }
}
