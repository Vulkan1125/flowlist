package dev.flowlist.android.icon

import android.graphics.Color as AndroidColor
import dev.flowlist.android.ui.AccentMode
import dev.flowlist.android.ui.Family
import dev.flowlist.android.ui.ThemeSettings

/** Maps the app's family, appearance and accent to one of the icon palettes. */
object IconThemes {
    fun autoTone(theme: ThemeSettings, dark: Boolean, accentArgb: Int): IconTone {
        val family = if (dark) theme.darkFamily else theme.family
        if (theme.accentMode == AccentMode.Theme) {
            when (family) {
                Family.Tomato, Family.Plain, Family.Paper ->
                    return if (dark) IconTone.Ink else IconTone.Paper
                Family.Mist -> return IconTone.Sage
                Family.Catppuccin, Family.Nord, Family.TokyoNight, Family.Midnight ->
                    return IconTone.Slate
                Family.Gruvbox, Family.Vesper -> return IconTone.Amber
                Family.Dracula -> return IconTone.Plum
                Family.Graphite -> return IconTone.Graphite
            }
        }
        val hsv = FloatArray(3)
        AndroidColor.colorToHSV(accentArgb, hsv)
        val hue = hsv[0]
        val saturation = hsv[1]
        if (saturation < 0.18f) return if (dark) IconTone.Ink else IconTone.Paper
        return when {
            hue < 15f || hue >= 345f -> if (dark) IconTone.Ink else IconTone.Paper
            hue < 65f -> IconTone.Amber
            hue < 185f -> IconTone.Sage
            hue < 260f -> IconTone.Slate
            else -> IconTone.Plum
        }
    }
}
