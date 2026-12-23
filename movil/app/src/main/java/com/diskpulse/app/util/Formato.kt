package com.diskpulse.app.util

import android.content.Context
import android.text.format.Formatter
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import java.text.DateFormat
import java.util.Date

fun Context.tam(b: Long): String = Formatter.formatFileSize(this, b)

@Composable
fun tam(b: Long): String = LocalContext.current.tam(b)

fun fecha(ms: Long): String = DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(ms))
