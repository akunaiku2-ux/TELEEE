package io.github.akunaiku2ux.teleee.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Hand-authored original gallery icon (mountain photograph glyph built from
 * rectangles/triangles). Other tabs use the Material Symbols core set to
 * keep one visual family without shipping the extended icon pack.
 */
val GalleryIcon: ImageVector = ImageVector.Builder(
    name = "Gallery",
    defaultWidth = 24.dp,
    defaultHeight = 24.dp,
    viewportWidth = 24f,
    viewportHeight = 24f,
).apply {
    path(fill = SolidColor(Color.Black), pathFillType = PathFillType.EvenOdd) {
        moveTo(3f, 5f)
        lineTo(21f, 5f)
        lineTo(21f, 19f)
        lineTo(3f, 19f)
        close()
        moveTo(5f, 7f)
        lineTo(19f, 7f)
        lineTo(19f, 17f)
        lineTo(5f, 17f)
        close()
    }
    path(fill = SolidColor(Color.Black)) {
        moveTo(5f, 17f)
        lineTo(10f, 11f)
        lineTo(13f, 14.5f)
        lineTo(15.5f, 12f)
        lineTo(19f, 17f)
        close()
    }
    path(fill = SolidColor(Color.Black)) {
        moveTo(15.5f, 8f)
        lineTo(18f, 8f)
        lineTo(18f, 10.5f)
        lineTo(15.5f, 10.5f)
        close()
    }
}.build()
