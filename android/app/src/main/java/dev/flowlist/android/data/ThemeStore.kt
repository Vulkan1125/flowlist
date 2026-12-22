package dev.flowlist.android.data

import android.content.Context
import dev.flowlist.android.ui.AccentMode
import dev.flowlist.android.ui.AccentPreset
import dev.flowlist.android.ui.AppearanceMode
import dev.flowlist.android.ui.Family
import dev.flowlist.android.ui.ThemeSettings

class ThemeStore(context: Context) {
    private val prefs = context.getSharedPreferences("flowlist.theme", Context.MODE_PRIVATE)

    fun load(): ThemeSettings {
        val light = Family.fromSlug(prefs.getString("family", null))
        val dark = prefs.getString("dark_family", null)
            ?.let(Family::fromSlug)
            ?: light
        return ThemeSettings(
            family = light,
            darkFamily = dark,
            mode = AppearanceMode.entries.firstOrNull {
                it.name == prefs.getString("mode", null)
            } ?: AppearanceMode.System,
            accentMode = AccentMode.entries.firstOrNull {
                it.name == prefs.getString("accent_mode", null)
            } ?: AccentMode.Theme,
            customAccent = AccentPreset.fromKey(prefs.getString("accent", null)),
            customAccentLight = parseAccentColor(prefs.getString("accent_light", null)),
            customAccentDark = parseAccentColor(prefs.getString("accent_dark", null)),
            amoled = prefs.getBoolean("amoled", false),
        )
    }

    fun save(settings: ThemeSettings) {
        prefs.edit()
            .putString("family", settings.family.slug)
            .putString("dark_family", settings.darkFamily.slug)
            .putString("mode", settings.mode.name)
            .putString("accent_mode", settings.accentMode.name)
            .putString("accent", settings.customAccent.key)
            .putString(
                "accent_light",
                settings.customAccentLight?.let { "#%06X".format(it and 0xFFFFFF) },
            )
            .putString(
                "accent_dark",
                settings.customAccentDark?.let { "#%06X".format(it and 0xFFFFFF) },
            )
            .putBoolean("amoled", settings.amoled)
            .commit()
    }
}

/** Stored accents are opaque `#RRGGBB`; give them full alpha for Compose. */
internal fun parseAccentColor(value: String?): Int? =
    value
        ?.trim()
        ?.removePrefix("#")
        ?.toLongOrNull(16)
        ?.let { (it and 0xFFFFFF).toInt() or 0xFF000000.toInt() }
