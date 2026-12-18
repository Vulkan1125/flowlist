package dev.flowlist.android.icon

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import dev.flowlist.android.R

enum class AppIcon(
    val key: String,
    val label: String,
    val alias: String,
) {
    OrigamiF("origami_f", "Origami F", ".IconOrigamiF"),
    Plane("plane", "Paper Plane", ".IconPlane"),
    Stack("stack", "Paper Stack", ".IconStack"),
    Folio("folio", "Paper Folio", ".IconFolio"),
    Cascade("cascade", "Cascade", ".IconCascade"),
    FoldedInk("folded_ink", "Folded Ink", ".IconFoldedInk"),
    FoldedPaper("folded_paper", "Folded Paper", ".IconFoldedPaper"),
    Checklist("checklist", "Checklist", ".IconChecklist");

    val resId: Int
        get() = when (this) {
            OrigamiF -> R.mipmap.ic_launcher_origami_f
            Plane -> R.mipmap.ic_launcher_plane
            Stack -> R.mipmap.ic_launcher_stack
            Folio -> R.mipmap.ic_launcher_folio
            Cascade -> R.mipmap.ic_launcher_cascade
            FoldedInk -> R.mipmap.ic_launcher_folded_ink
            FoldedPaper -> R.mipmap.ic_launcher_folded_paper
            Checklist -> R.mipmap.ic_launcher_checklist
        }

    /// A 192 px full-icon thumbnail for the Settings picker.
    val previewResId: Int
        get() = when (this) {
            OrigamiF -> R.drawable.ic_icon_origami_f
            Plane -> R.drawable.ic_icon_plane
            Stack -> R.drawable.ic_icon_stack
            Folio -> R.drawable.ic_icon_folio
            Cascade -> R.drawable.ic_icon_cascade
            FoldedInk -> R.drawable.ic_icon_folded_ink
            FoldedPaper -> R.drawable.ic_icon_folded_paper
            Checklist -> R.drawable.ic_icon_checklist
        }

    companion object {
        val DEFAULT = OrigamiF

        fun fromKey(key: String?): AppIcon = entries.firstOrNull { it.key == key } ?: DEFAULT
    }
}

object AppIcons {
    private const val PREFS = "flowlist.icons"

    fun current(context: Context): AppIcon {
        // The saved choice is authoritative; component state only helps when a
        // package update resets it. Old colour-plate keys fall back to Origami F.
        val stored = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getString("icon", null)
        if (stored != null) return AppIcon.fromKey(stored)
        val manager = context.packageManager
        for (icon in AppIcon.entries) {
            val state = manager.getComponentEnabledSetting(component(context, icon))
            if (state == PackageManager.COMPONENT_ENABLED_STATE_ENABLED) return icon
        }
        return AppIcon.DEFAULT
    }

    fun apply(context: Context, icon: AppIcon) {
        val manager = context.packageManager
        for (candidate in AppIcon.entries) {
            manager.setComponentEnabledSetting(
                component(context, candidate),
                if (candidate == icon) {
                    PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                } else {
                    PackageManager.COMPONENT_ENABLED_STATE_DISABLED
                },
                PackageManager.DONT_KILL_APP,
            )
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString("icon", icon.key)
            .apply()
    }

    private fun component(context: Context, icon: AppIcon): ComponentName =
        ComponentName(context.packageName, context.packageName + icon.alias)
}
