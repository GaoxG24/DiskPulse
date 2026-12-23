package com.diskpulse.app.ui.tema

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.diskpulse.app.R

private fun variable(res: Int, peso: Int) =
    Font(res, FontWeight(peso), variationSettings = FontVariation.Settings(FontVariation.weight(peso)))

/** Títulos y cifras: Sora, geométrica y moderna. */
val FamiliaTitulos = FontFamily(listOf(400, 500, 600, 700, 800).map { variable(R.font.sora, it) })

/** Texto de lectura y etiquetas: Plus Jakarta Sans, cálida y muy legible. */
val FamiliaCuerpo = FontFamily(listOf(400, 500, 600, 700).map { variable(R.font.plus_jakarta_sans, it) })

private val base = Typography()

private fun TextStyle.titulo(peso: FontWeight, espacio: Double = 0.0) =
    copy(fontFamily = FamiliaTitulos, fontWeight = peso, letterSpacing = espacio.sp)

private fun TextStyle.cuerpo(peso: FontWeight? = null) =
    copy(fontFamily = FamiliaCuerpo, fontWeight = peso ?: fontWeight)

val Tipos = Typography(
    displayLarge = base.displayLarge.titulo(FontWeight.Bold, -1.0),
    displayMedium = base.displayMedium.titulo(FontWeight.Bold, -0.8),
    displaySmall = base.displaySmall.titulo(FontWeight.Bold, -0.4),
    headlineLarge = base.headlineLarge.titulo(FontWeight.Bold, -0.4),
    headlineMedium = base.headlineMedium.titulo(FontWeight.SemiBold, -0.3),
    headlineSmall = base.headlineSmall.titulo(FontWeight.SemiBold, -0.2),
    titleLarge = base.titleLarge.titulo(FontWeight.SemiBold, -0.1),
    titleMedium = base.titleMedium.titulo(FontWeight.SemiBold),
    titleSmall = base.titleSmall.titulo(FontWeight.SemiBold),
    bodyLarge = base.bodyLarge.cuerpo(),
    bodyMedium = base.bodyMedium.cuerpo(),
    bodySmall = base.bodySmall.cuerpo(),
    labelLarge = base.labelLarge.cuerpo(FontWeight.SemiBold),
    labelMedium = base.labelMedium.cuerpo(FontWeight.Medium),
    labelSmall = base.labelSmall.cuerpo(FontWeight.Medium),
)

val Cifras = TextStyle(
    fontFamily = FamiliaTitulos,
    fontWeight = FontWeight.Bold,
    fontSize = 40.sp,
    lineHeight = 44.sp,
    letterSpacing = (-1).sp,
)
