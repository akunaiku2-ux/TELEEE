package io.github.akunaiku2ux.teleee.ui.components

import android.graphics.Bitmap
import android.graphics.Color
import androidx.compose.foundation.Image
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import com.google.zxing.common.BitMatrix
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.QrEncoder

/**
 * Scannable QR rendering of a login challenge URL. Falls back to the
 * raw payload text when encoding fails (empty/oversized), so the user
 * can still copy the link manually — never an empty box.
 */
@Composable
fun QrCodeImage(payload: String, modifier: Modifier = Modifier) {
    val matrix = remember(payload) { QrEncoder.encode(payload) }
    if (matrix == null) {
        Text(payload, fontFamily = FontFamily.Monospace, modifier = modifier)
    } else {
        val bitmap = remember(matrix) { matrix.toBitmap() }
        Image(
            bitmap = bitmap.asImageBitmap(),
            contentDescription = stringResource(R.string.auth_qr_code_desc),
            modifier = modifier,
        )
    }
}

private fun BitMatrix.toBitmap(): Bitmap {
    val pixels = IntArray(width * height)
    for (y in 0 until height) {
        for (x in 0 until width) {
            pixels[y * width + x] = if (get(x, y)) Color.BLACK else Color.WHITE
        }
    }
    return Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply {
        setPixels(pixels, 0, width, 0, 0, width, height)
    }
}
