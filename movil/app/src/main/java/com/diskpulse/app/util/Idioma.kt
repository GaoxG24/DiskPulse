package com.diskpulse.app.util

import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat

enum class Idioma(val tag: String) { Sistema(""), Es("es"), En("en") }

fun idiomaActual(): Idioma {
    val t = AppCompatDelegate.getApplicationLocales().toLanguageTags()
    return Idioma.entries.firstOrNull { it.tag.isNotEmpty() && t.startsWith(it.tag) } ?: Idioma.Sistema
}

fun fijarIdioma(i: Idioma) {
    AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(i.tag))
}
