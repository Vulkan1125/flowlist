package dev.flowlist.android.ui

import android.os.Build
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import dev.flowlist.android.R
import java.io.File

enum class Family(val slug: String, val label: String, val hint: String) {
    Tomato("tomato", "Tomato", "Red on white"),
    Plain("plain", "Plain", "White / ink"),
    Paper("paper", "Paper", "Warm neutral"),
    Mist("mist", "Mist", "Cool neutral"),
    Catppuccin("catppuccin", "Catppuccin", "Latte / Mocha"),
    Nord("nord", "Nord", "Snow / polar night"),
    Gruvbox("gruvbox", "Gruvbox", "Retro warm"),
    Dracula("dracula", "Dracula", "Alucard / purple night"),
    TokyoNight("tokyo-night", "Tokyo Night", "Day / neon city"),
    Vesper("vesper", "Vesper", "Ink and amber"),
    Graphite("graphite", "Graphite", "Warm grey"),
    Midnight("midnight", "Midnight", "Deep blue");

    companion object {
        fun fromSlug(slug: String?): Family =
            if (slug == "todoist") {
                Tomato
            } else {
                entries.firstOrNull { it.slug == slug } ?: Tomato
            }
    }
}

enum class AppearanceMode { System, Light, Dark }

enum class AccentMode { Theme, Wallpaper, Custom }

enum class AccentPreset(
    val key: String,
    val label: String,
    val light: Long,
    val dark: Long,
) {
    Ink("ink", "Ink", 0xFF181818, 0xFFF2F2F2),
    Red("red", "Red", 0xFFC0392B, 0xFFFF7B72),
    Orange("orange", "Orange", 0xFFB85C00, 0xFFFFA657),
    Amber("amber", "Amber", 0xFF8A5A00, 0xFFE3B341),
    Green("green", "Green", 0xFF1B6B3A, 0xFF56D364),
    Teal("teal", "Teal", 0xFF0B6B63, 0xFF39C5BB),
    Blue("blue", "Blue", 0xFF1F5FBF, 0xFF79B8FF),
    Indigo("indigo", "Indigo", 0xFF3B4CCA, 0xFFA5B4FC),
    Violet("violet", "Violet", 0xFF6B3FA0, 0xFFC297FF),
    Pink("pink", "Pink", 0xFFA61E63, 0xFFF778BA),
    Rose("rose", "Rose", 0xFFA1283C, 0xFFFF9AA8);

    companion object {
        fun fromKey(key: String?): AccentPreset =
            entries.firstOrNull { it.key == key } ?: Red
    }
}

data class ThemeSettings(
    /// The family used when the app is light, and the separate family used
    /// when it is dark. Keeping both lets a light Paper app switch to Nord at
    /// night without changing the light palette.
    val family: Family = Family.Tomato,
    val darkFamily: Family = Family.Tomato,
    val mode: AppearanceMode = AppearanceMode.System,
    val accentMode: AccentMode = AccentMode.Theme,
    val customAccent: AccentPreset = AccentPreset.Red,
    /// Freeform picked accents per appearance (ARGB). Null falls back to the preset.
    val customAccentLight: Int? = null,
    val customAccentDark: Int? = null,
    val amoled: Boolean = false,
)

data class FlowColors(
    val dark: Boolean,
    val background: Color,
    val field: Color,
    val raised: Color,
    val ink: Color,
    val faint: Color,
    val hairline: Color,
    val success: Color,
    val warning: Color,
    val danger: Color,
    val accent: Color,
    val onAccent: Color,
    /// Tonal surfaces for grouped content and elevated chrome. These are
    /// derived from the family palette so every theme keeps its own mood
    /// while cards, sheets and navigation share one calm material language.
    val card: Color = background,
    val sheet: Color = background,
)

private data class Palette(
    val background: Long,
    val field: Long,
    val raised: Long,
    val ink: Long,
    val faint: Long,
    val hairline: Long,
    val accent: Long,
    val danger: Long,
    val warning: Long,
    val success: Long,
)

private val palettes: Map<Family, Pair<Palette, Palette>> = mapOf(
    Family.Tomato to (
        Palette(0xFFFFFFFF, 0xFFF5F5F5, 0xFFFFFFFF, 0xFF202020, 0xFF808080, 0xFFEDEDED, 0xFFDC4C3E, 0xFFDC4C3E, 0xFFEB8909, 0xFF058527) to
            Palette(0xFF1F1F1F, 0xFF2B2B2B, 0xFF262626, 0xFFEEEEEE, 0xFF9E9E9E, 0xFF363636, 0xFFE8564A, 0xFFFF7066, 0xFFFF9A14, 0xFF4CC38A)
        ),
    Family.Plain to (
        Palette(0xFFFFFFFF, 0xFFF4F4F4, 0xFFFFFFFF, 0xFF0A0A0A, 0xFF707070, 0xFFEDEDED, 0xFF181818, 0xFFA61B1B, 0xFF6E4A00, 0xFF1B5F35) to
            Palette(0xFF0B0B0B, 0xFF1C1C1C, 0xFF1F1F1F, 0xFFF7F7F7, 0xFF919191, 0xFF282828, 0xFFF2F2F2, 0xFFF0B4B4, 0xFFE8C070, 0xFF9BD8AB)
        ),
    Family.Paper to (
        Palette(0xFFF7F4EE, 0xFFEFEBE3, 0xFFFFFDF9, 0xFF27241E, 0xFF746C63, 0xFFE7E2D8, 0xFF245690, 0xFF903933, 0xFF734E13, 0xFF305F3C) to
            Palette(0xFF1B1A18, 0xFF262421, 0xFF2A2926, 0xFFECE8E0, 0xFFA4A098, 0xFF302D29, 0xFF9CC5F4, 0xFFEEB3AB, 0xFFE6BB6A, 0xFF97CEA5)
        ),
    Family.Mist to (
        Palette(0xFFF2F5F7, 0xFFE8EEF2, 0xFFFCFDFF, 0xFF1E2933, 0xFF606E7C, 0xFFE0E7EC, 0xFF115F59, 0xFF8D3B36, 0xFF744D14, 0xFF255F45) to
            Palette(0xFF131922, 0xFF1D2530, 0xFF222C3B, 0xFFE6ECF5, 0xFF9AA4B0, 0xFF242E3C, 0xFF7DD3C7, 0xFFF5B4B4, 0xFFEBC06A, 0xFF7ED6A5)
        ),
    Family.Catppuccin to (
        Palette(0xFFEFF1F5, 0xFFE9EBF0, 0xFFFFFFFF, 0xFF3A3C50, 0xFF66697F, 0xFFDCE0E8, 0xFF0947C5, 0xFFA60C2E, 0xFF744910, 0xFF265E1A) to
            Palette(0xFF1E1E2E, 0xFF27273A, 0xFF313244, 0xFFCED7F4, 0xFF969AAD, 0xFF313244, 0xFF94BBFA, 0xFFF5A2B8, 0xFFF9E2AF, 0xFFA6E3A1)
        ),
    Family.Nord to (
        Palette(0xFFECEFF4, 0xFFE3E8EF, 0xFFFDFEFF, 0xFF2E3440, 0xFF5E6B85, 0xFFE5E9F0, 0xFF3C5475, 0xFF8B3841, 0xFF83402B, 0xFF455934) to
            Palette(0xFF2E3440, 0xFF383F4E, 0xFF3B4252, 0xFFFCFDFD, 0xFFB1B8C7, 0xFF3B4252, 0xFFC2E0E8, 0xFFEED5D6, 0xFFF1D8A8, 0xFFD1E0C6)
        ),
    Family.Gruvbox to (
        Palette(0xFFFBF1C7, 0xFFF2E5BD, 0xFFFFF9E6, 0xFF393534, 0xFF6E6158, 0xFFE5D5B5, 0xFF69440C, 0xFF9D0006, 0xFF882E03, 0xFF514D0A) to
            Palette(0xFF282828, 0xFF32302F, 0xFF3C3836, 0xFFEDEBB8, 0xFFA9A092, 0xFF3C3836, 0xFFFEB170, 0xFFFDAEA4, 0xFFFABD2F, 0xFFC6C929)
        ),
    Family.Dracula to (
        Palette(0xFFF8F8F2, 0xFFEFEFE9, 0xFFFFFBF5, 0xFF1F1F1F, 0xFF6C664B, 0xFFE8E8E0, 0xFF583CC5, 0xFF9F2E20, 0xFF675410, 0xFF12640A) to
            Palette(0xFF282A36, 0xFF313342, 0xFF343746, 0xFFF8F8F2, 0xFF98A3C4, 0xFF343746, 0xFFD4B9FB, 0xFFFFB0B0, 0xFFF1FA8C, 0xFF50FA7B)
        ),
    Family.TokyoNight to (
        Palette(0xFFE1E2E7, 0xFFD9DBE3, 0xFFF7F8FB, 0xFF2A3048, 0xFF565C85, 0xFFD8DCE8, 0xFF0F4490, 0xFF90072F, 0xFF6D3A00, 0xFF3A4C26) to
            Palette(0xFF1A1B26, 0xFF232433, 0xFF292E42, 0xFFCAD3F7, 0xFF8E96B8, 0xFF292E42, 0xFF96B7F9, 0xFFF99CAD, 0xFFE0AF68, 0xFF9ECE6A)
        ),
    Family.Vesper to (
        Palette(0xFFFBF6EF, 0xFFF3ECE2, 0xFFFFFDFA, 0xFF1A1A1A, 0xFF746D67, 0xFFEFE7DB, 0xFF8C4007, 0xFF9A340A, 0xFF7D4A06, 0xFF0D605A) to
            Palette(0xFF101010, 0xFF1A1A1A, 0xFF1C1C1C, 0xFFFFFFFF, 0xFF999999, 0xFF1F1F1F, 0xFFFFC799, 0xFFFF9D9D, 0xFFFFC799, 0xFF99FFE4)
        ),
    Family.Graphite to (
        Palette(0xFFF1F1EF, 0xFFE8E8E4, 0xFFFFFFFF, 0xFF232322, 0xFF6A6A66, 0xFFE3E3DF, 0xFF3F536D, 0xFF893833, 0xFF6B4C14, 0xFF345A42) to
            Palette(0xFF1B1A18, 0xFF252421, 0xFF2A2926, 0xFFECE8E0, 0xFFA4A098, 0xFF302D29, 0xFF9CC5F4, 0xFFEEB3AB, 0xFFE6BB6A, 0xFF97CEA5)
        ),
    Family.Midnight to (
        Palette(0xFFEEF2F9, 0xFFE3E9F3, 0xFFFCFDFF, 0xFF1B2433, 0xFF5E6C86, 0xFFE0E7F2, 0xFF2545C6, 0xFF982E22, 0xFF754A0C, 0xFF225D45) to
            Palette(0xFF131922, 0xFF1C2430, 0xFF222C3B, 0xFFE6ECF5, 0xFF9AA4B0, 0xFF242E3C, 0xFFADC3FF, 0xFFF5B4B4, 0xFFEBC06A, 0xFF7ED6A5)
        ),
)

data class ThemePreview(val background: Color, val ink: Color, val accent: Color)

fun themePreview(family: Family, dark: Boolean): ThemePreview {
    val pair = palettes[family] ?: palettes.getValue(Family.Tomato)
    val palette = if (dark) pair.second else pair.first
    val ink = Color(palette.ink)
    val accent = Color(palette.accent)
    val background = if (dark) {
        blend(Color(palette.background), Color.Black, 0.16f)
    } else {
        blend(blend(Color(palette.background), ink, 0.035f), accent, 0.012f)
    }
    return ThemePreview(
        background = background,
        ink = ink,
        accent = accent,
    )
}

@OptIn(ExperimentalTextApi::class)
private fun manrope(weight: Int) = Font(
    resId = R.font.manrope_variable,
    weight = FontWeight(weight),
    variationSettings = FontVariation.Settings(FontVariation.weight(weight)),
)

private val Manrope = FontFamily(
    manrope(400),
    manrope(500),
    manrope(600),
    manrope(700),
    manrope(800),
)

private val typography = Typography(
    displayLarge = TextStyle(
        fontFamily = Manrope,
        fontSize = 46.sp,
        lineHeight = 50.sp,
        fontWeight = FontWeight.W800,
        letterSpacing = (-1.5).sp,
    ),
    displayMedium = TextStyle(
        fontFamily = Manrope,
        fontSize = 40.sp,
        lineHeight = 44.sp,
        fontWeight = FontWeight.W800,
        letterSpacing = (-1.2).sp,
    ),
    displaySmall = TextStyle(
        fontFamily = Manrope,
        fontSize = 36.sp,
        lineHeight = 40.sp,
        fontWeight = FontWeight.W800,
        letterSpacing = (-1.0).sp,
    ),
    headlineLarge = TextStyle(
        fontFamily = Manrope,
        fontSize = 32.sp,
        lineHeight = 36.sp,
        fontWeight = FontWeight.W800,
        letterSpacing = (-0.7).sp,
    ),
    headlineMedium = TextStyle(
        fontFamily = Manrope,
        fontSize = 28.sp,
        lineHeight = 33.sp,
        fontWeight = FontWeight.W700,
        letterSpacing = (-0.5).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = Manrope,
        fontSize = 24.sp,
        lineHeight = 29.sp,
        fontWeight = FontWeight.W700,
        letterSpacing = (-0.3).sp,
    ),
    titleLarge = TextStyle(
        fontFamily = Manrope,
        fontSize = 22.sp,
        lineHeight = 27.sp,
        fontWeight = FontWeight.W700,
        letterSpacing = (-0.2).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = Manrope,
        fontSize = 17.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.W600,
        letterSpacing = (-0.1).sp,
    ),
    titleSmall = TextStyle(
        fontFamily = Manrope,
        fontSize = 15.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.W600,
    ),
    bodyLarge = TextStyle(
        fontFamily = Manrope,
        fontSize = 16.sp,
        lineHeight = 24.sp,
        fontWeight = FontWeight.W400,
    ),
    bodyMedium = TextStyle(
        fontFamily = Manrope,
        fontSize = 15.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.W400,
    ),
    bodySmall = TextStyle(
        fontFamily = Manrope,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.W400,
    ),
    labelLarge = TextStyle(
        fontFamily = Manrope,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.W600,
    ),
    labelMedium = TextStyle(
        fontFamily = Manrope,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        fontWeight = FontWeight.W500,
    ),
    labelSmall = TextStyle(
        fontFamily = Manrope,
        fontSize = 11.5.sp,
        lineHeight = 15.sp,
        fontWeight = FontWeight.W600,
        letterSpacing = 0.1.sp,
    ),
)

/** Shared Material 3 Expressive shapes and motion tokens. */
val FlowCardShape = RoundedCornerShape(24.dp)
val FlowSmallCardShape = RoundedCornerShape(18.dp)
val FlowFieldShape = RoundedCornerShape(16.dp)
val FlowSheetShape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
val FlowDialogShape = RoundedCornerShape(28.dp)

/** Keeps a modal bottom sheet (and its scrolled content) clear of the status bar. */
@Composable
fun Modifier.flowSheetInsets(): Modifier =
    windowInsetsPadding(WindowInsets.statusBars.only(WindowInsetsSides.Top))
val FlowFabShape = RoundedCornerShape(20.dp)
val FlowPillShape = CircleShape

object FlowMotion {
    val expressive = spring<Float>(
        dampingRatio = 0.62f,
        stiffness = Spring.StiffnessMediumLow,
    )
    val quick = spring<Float>(
        dampingRatio = 0.78f,
        stiffness = Spring.StiffnessMedium,
    )
    val effects = tween<Color>(durationMillis = 180)
}

private val flowShapes = Shapes(
    extraSmall = FlowFieldShape,
    small = RoundedCornerShape(16.dp),
    medium = RoundedCornerShape(20.dp),
    large = FlowCardShape,
    extraLarge = FlowDialogShape,
)

private fun blend(from: Color, to: Color, fraction: Float): Color =
    lerp(from, to, fraction.coerceIn(0f, 1f))

private fun onColor(color: Color): Color =
    if (color.luminance() > 0.55f) Color(0xFF111111) else Color.White

private fun contrastRatio(first: Color, second: Color): Float {
    val a = first.luminance()
    val b = second.luminance()
    return (maxOf(a, b) + 0.05f) / (minOf(a, b) + 0.05f)
}

private fun visibleHairline(raw: Color, surface: Color, ink: Color): Color {
    if (contrastRatio(raw, surface) >= 1.25f) return raw
    var fraction = 0.04f
    var result = raw
    while (fraction <= 0.5f) {
        result = blend(raw, ink, fraction)
        if (contrastRatio(result, surface) >= 1.25f) return result
        fraction += 0.04f
    }
    return result
}

/// Nudge a palette accent toward the theme ink until it reads on `surface`.
fun readableAccent(raw: Color, surface: Color, ink: Color, minimum: Float = 2.6f): Color {
    if (contrastRatio(raw, surface) >= minimum) return raw
    var fraction = 0.08f
    var result = raw
    while (fraction <= 0.7f) {
        result = blend(raw, ink, fraction)
        if (contrastRatio(result, surface) >= minimum) return result
        fraction += 0.08f
    }
    return result
}

fun themeColors(settings: ThemeSettings, dark: Boolean): FlowColors {
    val family = if (dark) settings.darkFamily else settings.family
    val pair = palettes[family] ?: palettes.getValue(Family.Tomato)
    val palette = if (dark) pair.second else pair.first
    val accent = when (settings.accentMode) {
        AccentMode.Theme -> Color(palette.accent)
        AccentMode.Custom -> {
            val picked = if (dark) settings.customAccentDark else settings.customAccentLight
            picked?.let { Color(it or 0xFF000000.toInt()) }
                ?: Color(if (dark) settings.customAccent.dark else settings.customAccent.light)
        }
        AccentMode.Wallpaper -> {
            Color(if (dark) settings.customAccent.dark else settings.customAccent.light)
        }
    }
    val onAccent = onColor(accent)
    val amoled = dark && settings.amoled
    val ink = Color(palette.ink)
    val rawBackground = Color(palette.background)
    // A quietly tinted canvas with clean raised cards gives every family real
    // surface hierarchy instead of grey cards floating on a white sheet.
    val background = when {
        amoled -> Color.Black
        dark -> blend(rawBackground, Color.Black, 0.16f)
        else -> blend(blend(rawBackground, ink, 0.035f), accent, 0.012f)
    }
    val card = when {
        amoled -> Color(0xFF131313)
        dark -> blend(background, ink, 0.075f)
        else -> Color(palette.raised)
    }
    val sheet = when {
        amoled -> Color(0xFF171717)
        dark -> blend(background, ink, 0.105f)
        else -> Color(palette.raised)
    }
    val raised = when {
        amoled -> Color(0xFF1C1C1C)
        dark -> blend(background, ink, 0.13f)
        else -> Color(palette.raised)
    }
    val field = when {
        amoled -> Color(0xFF1F1F1F)
        dark -> blend(card, ink, 0.07f)
        else -> blend(Color(palette.raised), ink, 0.045f)
    }
    // The per-family warning colours drift into brown in light mode, which
    // reads too close to danger red. Keep Tomato's orange and give every other
    // family one legible yellow/gold pair.
    val warning = if (family == Family.Tomato) {
        Color(palette.warning)
    } else {
        Color(if (dark) 0xFFFACC15 else 0xFFC69214)
    }
    val danger = if (family == Family.Tomato) {
        Color(palette.danger)
    } else {
        Color(if (dark) 0xFFFF7066 else 0xFFDC4C3E)
    }
    val hairline = if (amoled) {
        Color(0xFF242424)
    } else {
        visibleHairline(Color(palette.hairline), field, ink)
    }
    return FlowColors(
        dark = dark,
        background = background,
        field = field,
        raised = raised,
        ink = ink,
        faint = Color(palette.faint),
        hairline = hairline,
        success = Color(palette.success),
        warning = warning,
        danger = danger,
        accent = accent,
        onAccent = onAccent,
        card = card,
        sheet = sheet,
    )
}

private fun flowColorScheme(
    dark: Boolean,
    colors: FlowColors,
    dynamic: ColorScheme?,
): ColorScheme {
    val primaryContainer = dynamic?.primaryContainer
        ?: blend(colors.background, colors.accent, if (dark) 0.28f else 0.14f)
    val onPrimaryContainer = dynamic?.onPrimaryContainer
        ?: if (dark) blend(colors.accent, colors.ink, 0.55f) else blend(colors.accent, colors.ink, 0.35f)
    val surface = colors.background
    val onSurface = colors.ink
    val surfaceVariant = colors.field
    val onSurfaceVariant = colors.faint
    val outline = blend(colors.hairline, colors.faint, 0.35f)
    val surfaceContainer = blend(colors.card, colors.field, 0.5f)
    val surfaceContainerHigh = colors.field
    val surfaceContainerHighest = blend(colors.field, colors.ink, 0.04f)
    val secondary = dynamic?.secondary ?: colors.faint
    val onSecondary = dynamic?.onSecondary ?: onColor(secondary)
    val secondaryContainer = dynamic?.secondaryContainer ?: colors.field
    val onSecondaryContainer = dynamic?.onSecondaryContainer ?: colors.ink
    val tertiary = dynamic?.tertiary ?: colors.success
    val onTertiary = dynamic?.onTertiary ?: onColor(tertiary)
    val tertiaryContainer = dynamic?.tertiaryContainer
        ?: blend(colors.background, colors.success, if (dark) 0.26f else 0.14f)
    val onTertiaryContainer = dynamic?.onTertiaryContainer ?: colors.ink
    val errorContainer = blend(colors.background, colors.danger, if (dark) 0.28f else 0.13f)
    val base = if (dark) {
        darkColorScheme(
            primary = colors.accent,
            onPrimary = colors.onAccent,
            primaryContainer = primaryContainer,
            onPrimaryContainer = onPrimaryContainer,
            secondary = secondary,
            onSecondary = onSecondary,
            secondaryContainer = secondaryContainer,
            onSecondaryContainer = onSecondaryContainer,
            tertiary = tertiary,
            onTertiary = onTertiary,
            tertiaryContainer = tertiaryContainer,
            onTertiaryContainer = onTertiaryContainer,
            background = colors.background,
            onBackground = colors.ink,
            surface = surface,
            onSurface = onSurface,
            surfaceVariant = surfaceVariant,
            onSurfaceVariant = onSurfaceVariant,
            surfaceTint = colors.accent,
            inverseSurface = colors.ink,
            inverseOnSurface = colors.background,
            inversePrimary = colors.accent,
            error = colors.danger,
            onError = onColor(colors.danger),
            errorContainer = errorContainer,
            onErrorContainer = colors.danger,
            outline = outline,
            outlineVariant = colors.hairline,
            scrim = Color.Black,
            surfaceBright = surface,
            surfaceDim = blend(colors.background, colors.ink, 0.08f),
            surfaceContainerLowest = colors.background,
            surfaceContainerLow = colors.card,
            surfaceContainer = surfaceContainer,
            surfaceContainerHigh = surfaceContainerHigh,
            surfaceContainerHighest = surfaceContainerHighest,
        )
    } else {
        lightColorScheme(
            primary = colors.accent,
            onPrimary = colors.onAccent,
            primaryContainer = primaryContainer,
            onPrimaryContainer = onPrimaryContainer,
            secondary = secondary,
            onSecondary = onSecondary,
            secondaryContainer = secondaryContainer,
            onSecondaryContainer = onSecondaryContainer,
            tertiary = tertiary,
            onTertiary = onTertiary,
            tertiaryContainer = tertiaryContainer,
            onTertiaryContainer = onTertiaryContainer,
            background = colors.background,
            onBackground = colors.ink,
            surface = surface,
            onSurface = onSurface,
            surfaceVariant = surfaceVariant,
            onSurfaceVariant = onSurfaceVariant,
            surfaceTint = colors.accent,
            inverseSurface = colors.ink,
            inverseOnSurface = colors.background,
            inversePrimary = colors.accent,
            error = colors.danger,
            onError = onColor(colors.danger),
            errorContainer = errorContainer,
            onErrorContainer = colors.danger,
            outline = outline,
            outlineVariant = colors.hairline,
            scrim = Color.Black,
            surfaceBright = surface,
            surfaceDim = blend(colors.background, colors.ink, 0.08f),
            surfaceContainerLowest = colors.background,
            surfaceContainerLow = colors.card,
            surfaceContainer = surfaceContainer,
            surfaceContainerHigh = surfaceContainerHigh,
            surfaceContainerHighest = surfaceContainerHighest,
        )
    }
    return base
}

@Composable
fun FlowlistTheme(
    settings: ThemeSettings,
    background: AppBackground = AppBackground.None,
    backgroundScrim: Color? = null,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val systemDark = isSystemInDarkTheme()
    val dark = when (settings.mode) {
        AppearanceMode.System -> systemDark
        AppearanceMode.Light -> false
        AppearanceMode.Dark -> true
    }
    var colors = themeColors(settings, dark)
    var dynamicScheme: ColorScheme? = null
    if (settings.accentMode == AccentMode.Wallpaper && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        dynamicScheme = if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        val accent = dynamicScheme.primary
        colors = colors.copy(
            accent = accent,
            onAccent = onColor(accent),
        )
    }
    val baseColors = colors
    // The ambient layer gets exactly one scrim under the main content. A photo
    // needs a heavier veil than a low-contrast gradient so task text never
    // competes with the image. Every card, sheet and menu keeps the opaque
    // theme surface regardless.
    val ambientScrim = backgroundScrim ?: baseColors.background.copy(
        alpha = if (background is AppBackground.Custom) 0.45f else 0.62f,
    )
    val scheme = flowColorScheme(dark, baseColors, dynamicScheme)
    CompositionLocalProvider(LocalFlow provides baseColors) {
        MaterialTheme(
            colorScheme = scheme,
            typography = typography,
            shapes = flowShapes,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(baseColors.background),
            ) {
                when (val layer = background) {
                    AppBackground.None -> Unit
                    is AppBackground.Ambient -> Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(layer.preset.brush(dark)),
                    )
                    is AppBackground.Custom -> {
                        AsyncImage(
                            model = File(layer.path),
                            contentDescription = null,
                            contentScale = ContentScale.Crop,
                            alpha = layer.opacity,
                            modifier = Modifier.fillMaxSize(),
                        )
                    }
                }
                if (background.active) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(ambientScrim),
                    )
                }
                content()
            }
        }
    }
}

val flow: FlowColors
    @Composable get() = LocalFlow.current

val LocalFlow = staticCompositionLocalOf {
    FlowColors(
        dark = false,
        background = Color(0xFFF5F2F1),
        field = Color(0xFFF3F1EF),
        raised = Color.White,
        ink = Color(0xFF202020),
        faint = Color(0xFF7A7775),
        hairline = Color(0xFFE9E5E3),
        success = Color(0xFF058527),
        warning = Color(0xFFEB8909),
        danger = Color(0xFFDC4C3E),
        accent = Color(0xFFDC4C3E),
        onAccent = Color.White,
        card = Color.White,
        sheet = Color.White,
    )
}

/** Resolves the appearance for the system bar icons. */
@Composable
fun ThemeSettings.isDark(): Boolean = when (mode) {
    AppearanceMode.System -> isSystemInDarkTheme()
    AppearanceMode.Light -> false
    AppearanceMode.Dark -> true
}
