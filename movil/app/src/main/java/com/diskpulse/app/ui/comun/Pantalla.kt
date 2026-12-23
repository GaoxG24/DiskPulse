package com.diskpulse.app.ui.comun

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MediumTopAppBar
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.diskpulse.app.R
import com.diskpulse.app.ui.tema.Esp

/** Cabecera con forma de frente de cajón: tinte de marca, base redondeada y un pequeño tirador. */
@Composable
fun FrenteCajon(modifier: Modifier = Modifier, contenido: @Composable () -> Unit) {
    val c = MaterialTheme.colorScheme
    Box(
        modifier
            .clip(RoundedCornerShape(bottomStart = 28.dp, bottomEnd = 28.dp))
            .background(
                Brush.linearGradient(
                    listOf(lerp(c.surface, c.primaryContainer, 0.95f), lerp(c.surface, c.secondaryContainer, 0.4f)),
                ),
            ),
    ) {
        contenido()
        Box(
            Modifier.align(Alignment.BottomCenter).padding(bottom = 5.dp)
                .size(width = 34.dp, height = 4.dp).clip(CircleShape).background(c.primary.copy(alpha = 0.28f)),
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Cabecera(
    titulo: String,
    scroll: TopAppBarScrollBehavior,
    atras: (() -> Unit)? = null,
    insignia: @Composable () -> Unit = {},
    acciones: @Composable RowScope.() -> Unit = {},
) {
    FrenteCajon {
        MediumTopAppBar(
            title = {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Esp.s),
                ) {
                    Text(titulo, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                    insignia()
                }
            },
            navigationIcon = {
                if (atras != null) {
                    IconButton(atras) { Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.atras)) }
                }
            },
            actions = acciones,
            scrollBehavior = scroll,
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                scrolledContainerColor = Color.Transparent,
            ),
        )
    }
}

@Composable
fun Centrado(modifier: Modifier = Modifier, contenido: @Composable () -> Unit) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = Esp.anchoMax).fillMaxSize()) { contenido() }
    }
}
