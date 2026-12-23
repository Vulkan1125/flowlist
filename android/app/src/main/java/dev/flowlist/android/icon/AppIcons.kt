package dev.flowlist.android.icon

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import dev.flowlist.android.R

enum class IconShape(val key: String, val label: String) {
    Original("original", "Original"),
    OrigamiF("origami_f", "Origami F"),
    Plane("plane", "Paper Plane"),
    Stack("stack", "Paper Stack"),
    Fan("fan", "Paper Fan"),
    Folio("folio", "Paper Folio"),
    Cascade("cascade", "Cascade"),
    Folded("folded", "Folded Check"),
    Checklist("checklist", "Checklist"),
}

enum class IconTone(
    val key: String,
    val label: String,
    val bgTop: Long,
    val bgBottom: Long,
    val light: Boolean,
) {
    Paper("paper", "Paper", 0xFFEFE3D2, 0xFFDCCBB3, true),
    Ink("ink", "Ink", 0xFF2A241F, 0xFF181513, false),
    Terracotta("terracotta", "Terracotta", 0xFFC05A45, 0xFF9D4637, false),
    Slate("slate", "Slate", 0xFF3D82CC, 0xFF21599E, false),
    Sage("sage", "Sage", 0xFF50856A, 0xFF3B6650, false),
    Amber("amber", "Amber", 0xFFC57A35, 0xFF9F5F24, false),
    Plum("plum", "Plum", 0xFF735D9E, 0xFF57437F, false),
    Graphite("graphite", "Graphite", 0xFF45413D, 0xFF2E2B28, false),
}

enum class IconColor(val key: String, val label: String, val tone: IconTone?) {
    Theme("theme", "Theme", null),
    Ink("ink", "Ink", IconTone.Ink),
    Terracotta("terracotta", "Terracotta", IconTone.Terracotta),
    Slate("slate", "Slate", IconTone.Slate),
    Sage("sage", "Sage", IconTone.Sage),
    Amber("amber", "Amber", IconTone.Amber),
    Plum("plum", "Plum", IconTone.Plum),
    Graphite("graphite", "Graphite", IconTone.Graphite),
}

data class IconSelection(
    val shape: IconShape = IconShape.Original,
    val color: IconColor = IconColor.Slate,
)

object AppIcons {
    private const val PREFS = "flowlist.icons"
    private const val SCHEMA = 2
    private val DEFAULT = IconSelection()

    private fun prefs(context: Context) =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun aliasName(shape: IconShape, tone: IconTone) =
        ".Icon_${shape.key}_${tone.key}"

    private fun legacyShape(key: String?): IconShape? = when (key) {
        "folded_ink", "folded_paper" -> IconShape.Folded
        else -> IconShape.entries.firstOrNull { it.key == key }
    }

    fun currentSelection(context: Context): IconSelection {
        val store = prefs(context)
        if (store.getInt("schema", 0) < SCHEMA) return DEFAULT
        val shapeKey = store.getString("shape", null)
        val colorKey = store.getString("color", null)
        if (shapeKey != null) {
            val shape = IconShape.entries.firstOrNull { it.key == shapeKey } ?: DEFAULT.shape
            val color = IconColor.entries.firstOrNull { it.key == colorKey } ?: IconColor.Theme
            return IconSelection(shape, color)
        }
        // Migrate the earlier single-axis icon picker (and colour plates).
        val legacy = store.getString("icon", null)
        if (legacy != null) {
            return IconSelection(legacyShape(legacy) ?: DEFAULT.shape, IconColor.Theme)
        }
        // Component state only helps when preferences were reset on update.
        val manager = context.packageManager
        for (shape in IconShape.entries) {
            for (tone in IconTone.entries) {
                val component = ComponentName(
                    context.packageName,
                    context.packageName + aliasName(shape, tone),
                )
                if (manager.getComponentEnabledSetting(component) ==
                    PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                ) {
                    val color = if (tone == IconTone.Paper) {
                        IconColor.Theme
                    } else {
                        IconColor.entries.firstOrNull { it.tone == tone } ?: IconColor.Theme
                    }
                    return IconSelection(shape, color)
                }
            }
        }
        return DEFAULT
    }

    fun resolvedTone(selection: IconSelection, autoTone: IconTone): IconTone =
        selection.color.tone ?: autoTone

    /** Applies the chosen shape and colour, returning true if anything changed. */
    fun apply(context: Context, selection: IconSelection, autoTone: IconTone): Boolean {
        val tone = resolvedTone(selection, autoTone)
        val store = prefs(context)
        val shapeChanged = store.getString("shape", null) != selection.shape.key
        val colorChanged = store.getString("color", null) != selection.color.key
        val toneChanged = store.getString("tone", null) != tone.key
        val legacy = store.getString("icon", null) != null
        val schemaOld = store.getInt("schema", 0) < SCHEMA
        if (!shapeChanged && !colorChanged && !toneChanged && !legacy && !schemaOld) return false
        val manager = context.packageManager
        val target = aliasName(selection.shape, tone)
        for (shape in IconShape.entries) {
            for (candidate in IconTone.entries) {
                val alias = aliasName(shape, candidate)
                manager.setComponentEnabledSetting(
                    ComponentName(context.packageName, context.packageName + alias),
                    if (alias == target) {
                        PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                    } else {
                        PackageManager.COMPONENT_ENABLED_STATE_DISABLED
                    },
                    PackageManager.DONT_KILL_APP,
                )
            }
        }
        store.edit()
            .putString("shape", selection.shape.key)
            .putString("color", selection.color.key)
            .putString("tone", tone.key)
            .putInt("schema", SCHEMA)
            .remove("icon")
            .apply()
        return true
    }

    /**
     * Migrates dev-era selections to the classic Original + Slate default once,
     * and re-applies a Follow-theme icon when the app theme or appearance changes.
     */
    fun syncTheme(context: Context, autoTone: IconTone): Boolean {
        val store = prefs(context)
        if (store.getInt("schema", 0) < SCHEMA) {
            return apply(context, DEFAULT, autoTone)
        }
        val selection = currentSelection(context)
        if (selection.color != IconColor.Theme) return false
        return apply(context, selection, autoTone)
    }

    fun currentSelectionWithTone(context: Context): Pair<IconSelection, IconTone> {
        val selection = currentSelection(context)
        val tone = prefs(context).getString("tone", null)
            ?.let { key -> IconTone.entries.firstOrNull { it.key == key } }
            ?: selection.color.tone
            ?: IconTone.Slate
        return selection to tone
    }

    fun currentResId(context: Context): Int {
        val (selection, tone) = currentSelectionWithTone(context)
        return resourceId(
            context,
            "mipmap",
            "ic_launcher_${selection.shape.key}_${tone.key}",
        ) ?: R.mipmap.ic_launcher_original_slate
    }

    fun foregroundResId(context: Context, shape: IconShape, tone: IconTone): Int =
        resourceId(
            context,
            "drawable",
            "ic_launcher_foreground_${shape.key}_${tone.key}",
        ) ?: resourceId(
            context,
            "drawable",
            "ic_launcher_foreground_original_slate",
        ) ?: 0

    private fun resourceId(context: Context, type: String, name: String): Int? {
        val id = context.resources.getIdentifier(name, type, context.packageName)
        return id.takeIf { it != 0 }
    }
}
