package dev.flowlist.android.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import dev.flowlist.android.icon.AppIcons
import dev.flowlist.android.icon.IconShape
import dev.flowlist.android.icon.IconTone

/** The chosen Flowlist app icon as a rounded, colored badge. */
@Composable
fun AppIconBadge(
    shape: IconShape,
    tone: IconTone,
    size: Dp,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val resId = remember(shape, tone) {
        AppIcons.foregroundResId(context, shape, tone)
    }
    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(size * 0.28f))
            .background(
                Brush.verticalGradient(
                    listOf(Color(tone.bgTop), Color(tone.bgBottom)),
                ),
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (resId != 0) {
            Image(
                painter = painterResource(resId),
                contentDescription = null,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .scale(1.12f),
            )
        }
    }
}

/** The app icon currently selected in Appearance, for reminder screens. */
@Composable
fun CurrentAppIconBadge(size: Dp, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val resolved = remember {
        AppIcons.currentSelectionWithTone(context)
    }
    AppIconBadge(
        shape = resolved.first.shape,
        tone = resolved.second,
        size = size,
        modifier = modifier,
    )
}
