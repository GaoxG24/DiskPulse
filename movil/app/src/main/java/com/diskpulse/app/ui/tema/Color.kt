package com.diskpulse.app.ui.tema

import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.ui.graphics.Color

/**
 * Paleta de marca: colores puros y luminosos. Azul eléctrico como principal, verde como secundario y
 * frambuesa como acento; celeste, naranja, ámbar y violeta acompañan en categorías y dibujos.
 */
object PaletaMarca {
    val Azul = Color(0xFF0066FF)
    val Menta = Color(0xFF2EE66B)
    val Coral = Color(0xFFFF6B35)
    val Ambar = Color(0xFFFFC400)
}

/** En claro el fondo es casi blanco y el color lo ponen los acentos, sin tonos apagados. */
val Claro = lightColorScheme(
    primary = Color(0xFF0066FF),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFD2E5FF),
    onPrimaryContainer = Color(0xFF00296B),
    inversePrimary = Color(0xFF8CBBFF),
    secondary = Color(0xFF00994D),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFB8F8D4),
    onSecondaryContainer = Color(0xFF00391C),
    tertiary = Color(0xFFF5246E),
    onTertiary = Color(0xFFFFFFFF),
    tertiaryContainer = Color(0xFFFFDCE8),
    onTertiaryContainer = Color(0xFF5A0026),
    error = Color(0xFFE5002B),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDADC),
    onErrorContainer = Color(0xFF410006),
    background = Color(0xFFF7FBFF),
    onBackground = Color(0xFF0B1B33),
    surface = Color(0xFFF7FBFF),
    onSurface = Color(0xFF0B1B33),
    surfaceVariant = Color(0xFFDCEBFF),
    onSurfaceVariant = Color(0xFF33476B),
    outline = Color(0xFF5F7AA8),
    outlineVariant = Color(0xFFC4DBFA),
    inverseSurface = Color(0xFF1C2B45),
    inverseOnSurface = Color(0xFFEEF5FF),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFFFFFFF),
    surfaceContainer = Color(0xFFEDF5FF),
    surfaceContainerHigh = Color(0xFFE4F0FF),
    surfaceContainerHighest = Color(0xFFD8E9FF),
)

/** En oscuro el fondo es un azul noche casi negro, para que los mismos colores, más claros, brillen. */
val Oscuro = darkColorScheme(
    primary = Color(0xFF4FA8FF),
    onPrimary = Color(0xFF00224D),
    primaryContainer = Color(0xFF0B4AA8),
    onPrimaryContainer = Color(0xFFDCEBFF),
    inversePrimary = Color(0xFF0057D9),
    secondary = Color(0xFF2EF08A),
    onSecondary = Color(0xFF003A1C),
    secondaryContainer = Color(0xFF006B38),
    onSecondaryContainer = Color(0xFFC2FFDC),
    tertiary = Color(0xFFFF6FA5),
    onTertiary = Color(0xFF52001F),
    tertiaryContainer = Color(0xFF9C1150),
    onTertiaryContainer = Color(0xFFFFDCE8),
    error = Color(0xFFFF6B74),
    onError = Color(0xFF4A000A),
    errorContainer = Color(0xFF93001C),
    onErrorContainer = Color(0xFFFFDADC),
    background = Color(0xFF0A0F1C),
    onBackground = Color(0xFFEEF3FF),
    surface = Color(0xFF0A0F1C),
    onSurface = Color(0xFFEEF3FF),
    surfaceVariant = Color(0xFF2A3756),
    onSurfaceVariant = Color(0xFFBECBE6),
    outline = Color(0xFF7E90B8),
    outlineVariant = Color(0xFF2C3A5A),
    inverseSurface = Color(0xFFE8F0FF),
    inverseOnSurface = Color(0xFF16223A),
    surfaceContainerLowest = Color(0xFF070B15),
    surfaceContainerLow = Color(0xFF111A2E),
    surfaceContainer = Color(0xFF15203A),
    surfaceContainerHigh = Color(0xFF1C2947),
    surfaceContainerHighest = Color(0xFF253459),
)
