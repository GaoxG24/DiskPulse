package com.diskpulse.app.ui.comun

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback

class Haptico(private val h: HapticFeedback) {
    fun toque() = h.performHapticFeedback(HapticFeedbackType.SegmentTick)
    fun largo() = h.performHapticFeedback(HapticFeedbackType.LongPress)
    fun ok() = h.performHapticFeedback(HapticFeedbackType.Confirm)
    fun mal() = h.performHapticFeedback(HapticFeedbackType.Reject)
}

@Composable
fun rememberHaptico(): Haptico {
    val h = LocalHapticFeedback.current
    return remember(h) { Haptico(h) }
}
