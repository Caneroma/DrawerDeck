package com.rijhan.deck.ui.theme

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import kotlin.math.pow

/**
 * One colour theme. Every theme is dark. The fields are the stored values;
 * hairlines, outlines and scrims are derived from them so a theme only needs
 * its base colours. The Material extras have defaults derived from the base
 * colours, and each built-in theme may pass its own.
 */
data class DeckPalette(
    val id: String,
    val name: String,
    val background: Color,
    val surface: Color,
    val raised: Color,
    val highest: Color,
    val well: Color,
    val text: Color,
    val muted: Color,
    val faint: Color,
    val primary: Color,
    val primaryDim: Color,
    val onPrimary: Color,
    val success: Color,
    val warning: Color,
    val danger: Color,
    val info: Color,
    /** Alpha of the low emphasis outline over the text colour. Raised per theme where 40 percent fails 3:1. */
    val outlineAlpha: Float = 0.40f,
    val secondary: Color = lerp(text, muted, 0.5f),
    val primaryContainer: Color = lerp(background, primary, 0.25f),
    val onPrimaryContainer: Color = lerp(primary, Color.White, 0.6f),
    val inversePrimary: Color = lerp(primary, Color.Black, 0.45f),
    val errorContainer: Color = lerp(background, danger, 0.25f),
    val onErrorContainer: Color = lerp(danger, Color.White, 0.6f),
    val materialOutline: Color = lerp(background, text, 0.3f),
    val materialOutlineVariant: Color = lerp(background, text, 0.12f),
    val surfaceBright: Color = lerp(raised, highest, 0.5f),
    val surfaceContainerLow: Color = lerp(background, surface, 0.5f),
    val surfaceContainerHigh: Color = lerp(surface, raised, 0.5f),
) {
    /** Text at 10 percent: hairline separators. */
    val hairline: Color get() = text.copy(alpha = 0.10f)

    /** Text at 20 percent: strong hairlines, handles and switch borders. */
    val hairlineStrong: Color get() = text.copy(alpha = 0.20f)

    /** Text at [outlineAlpha] (40 percent unless a theme needs more): outlines of low emphasis actions. */
    val outline: Color get() = text.copy(alpha = outlineAlpha)

    /** Background at 80 percent: camera overlays. */
    val scrim: Color get() = background.copy(alpha = 0.80f)

    /** Background at 70 percent: modal sheets. */
    val sheetScrim: Color get() = background.copy(alpha = 0.70f)

    /**
     * Text and icon colour for the accent. It equals [primary] when that passes 4.5:1 on every
     * fill. Otherwise it moves toward [text] in 5 percent steps until it does.
     */
    val accentLabel: Color = deriveAccentLabel(primary, text, background, surface, raised)
}

private const val LABEL_MINIMUM_CONTRAST = 4.5

private fun deriveAccentLabel(accent: Color, text: Color, background: Color, surface: Color, raised: Color): Color {
    val fills = listOf(background, surface, raised)
    for (step in 0..20) {
        val candidate = if (step == 0) accent else lerp(accent, text, step / 20f)
        if (fills.all { contrastRatio(candidate, it) >= LABEL_MINIMUM_CONTRAST }) return candidate
    }
    return text
}

private fun contrastRatio(a: Color, b: Color): Double {
    val la = relativeLuminance(a)
    val lb = relativeLuminance(b)
    return (maxOf(la, lb) + 0.05) / (minOf(la, lb) + 0.05)
}

private fun relativeLuminance(color: Color): Double {
    fun linear(channel: Double): Double =
        if (channel <= 0.03928) channel / 12.92 else ((channel + 0.055) / 1.055).pow(2.4)
    return 0.2126 * linear(color.red.toDouble()) +
        0.7152 * linear(color.green.toDouble()) +
        0.0722 * linear(color.blue.toDouble())
}

/** The built-in themes. Ids are stored in settings, so they must not change once shipped. */
object DeckPalettes {
    val Deck = DeckPalette(
        id = "deck",
        name = "Deck",
        background = Color(0xFF0B0C0A),
        surface = Color(0xFF151613),
        raised = Color(0xFF1C1D19),
        highest = Color(0xFF262721),
        well = Color(0xFF0D0E0B),
        text = Color(0xFFF3F1E8),
        muted = Color(0xFFA3A599),
        faint = Color(0xFF8A8C80),
        primary = Color(0xFFDAFA9C),
        primaryDim = Color(0xFFB8D67E),
        onPrimary = Color(0xFF0B0C0A),
        success = Color(0xFF4ADE80),
        warning = Color(0xFFFBBF24),
        danger = Color(0xFFF87171),
        info = Color(0xFF60A5FA),
        secondary = Color(0xFFD5D3C8),
        primaryContainer = Color(0xFF2C3A1B),
        onPrimaryContainer = Color(0xFFE6F9C4),
        inversePrimary = Color(0xFF5C7A2E),
        errorContainer = Color(0xFF3B1518),
        onErrorContainer = Color(0xFFFFDAD6),
        materialOutline = Color(0xFF4A4C42),
        materialOutlineVariant = Color(0xFF2A2B25),
        surfaceBright = Color(0xFF30312A),
        surfaceContainerLow = Color(0xFF11120F),
        surfaceContainerHigh = Color(0xFF1A1B17),
    )

    val GitHubDark = DeckPalette(
        id = "github-dark",
        name = "GitHub Dark",
        background = Color(0xFF0D1117),
        surface = Color(0xFF161B22),
        raised = Color(0xFF21262D),
        highest = Color(0xFF30363D),
        well = Color(0xFF010409),
        text = Color(0xFFE6EDF3),
        muted = Color(0xFF8B949E),
        faint = Color(0xFF858D97),
        primary = Color(0xFF58A6FF),
        primaryDim = Color(0xFF388BFD),
        onPrimary = Color(0xFF0D1117),
        success = Color(0xFF3FB950),
        warning = Color(0xFFD29922),
        danger = Color(0xFFF85149),
        info = Color(0xFF79C0FF),
    )

    val GitHubDarkDimmed = DeckPalette(
        id = "github-dimmed",
        name = "GitHub Dark Dimmed",
        background = Color(0xFF22272E),
        surface = Color(0xFF2C323A),
        raised = Color(0xFF373E47),
        highest = Color(0xFF434A54),
        well = Color(0xFF1C2128),
        text = Color(0xFFADBAC7),
        muted = Color(0xFF9CA9B6),
        faint = Color(0xFF9CA9B6),
        primary = Color(0xFF539BF5),
        primaryDim = Color(0xFF4184E4),
        onPrimary = Color(0xFF22272E),
        success = Color(0xFF59AC5C),
        warning = Color(0xFFC69026),
        danger = Color(0xFFEE8D88),
        info = Color(0xFF6CB6FF),
        outlineAlpha = 0.60f,
    )

    val CatppuccinMocha = DeckPalette(
        id = "catppuccin-mocha",
        name = "Catppuccin Mocha",
        background = Color(0xFF1E1E2E),
        surface = Color(0xFF232334),
        raised = Color(0xFF313244),
        highest = Color(0xFF45475A),
        well = Color(0xFF181825),
        text = Color(0xFFCDD6F4),
        muted = Color(0xFFA6ADC8),
        faint = Color(0xFF949AB4),
        primary = Color(0xFFCBA6F7),
        primaryDim = Color(0xFFB48EF0),
        onPrimary = Color(0xFF1E1E2E),
        success = Color(0xFFA6E3A1),
        warning = Color(0xFFF9E2AF),
        danger = Color(0xFFF38BA8),
        info = Color(0xFF89B4FA),
        outlineAlpha = 0.45f,
    )

    val Dracula = DeckPalette(
        id = "dracula",
        name = "Dracula",
        background = Color(0xFF282A36),
        surface = Color(0xFF30323F),
        raised = Color(0xFF44475A),
        highest = Color(0xFF565B70),
        well = Color(0xFF21222C),
        text = Color(0xFFF8F8F2),
        muted = Color(0xFFAEB6CC),
        faint = Color(0xFFAEB6CC),
        primary = Color(0xFFBD93F9),
        primaryDim = Color(0xFFA77EE6),
        onPrimary = Color(0xFF282A36),
        success = Color(0xFF50FA7B),
        warning = Color(0xFFF1FA8C),
        danger = Color(0xFFFF9B9B),
        info = Color(0xFF8BE9FD),
        outlineAlpha = 0.44f,
    )

    val Nord = DeckPalette(
        id = "nord",
        name = "Nord",
        background = Color(0xFF2E3440),
        surface = Color(0xFF3B4252),
        raised = Color(0xFF434C5E),
        highest = Color(0xFF4C566A),
        well = Color(0xFF272C36),
        text = Color(0xFFECEFF4),
        muted = Color(0xFFD8DEE9),
        faint = Color(0xFFB4BCC9),
        primary = Color(0xFF88C0D0),
        primaryDim = Color(0xFF81A1C1),
        onPrimary = Color(0xFF2E3440),
        success = Color(0xFFA3BE8C),
        warning = Color(0xFFEBCB8B),
        danger = Color(0xFFDFB0B4),
        info = Color(0xFF9AB0CB),
        outlineAlpha = 0.48f,
    )

    val TokyoNight = DeckPalette(
        id = "tokyo-night",
        name = "Tokyo Night",
        background = Color(0xFF1A1B26),
        surface = Color(0xFF1F2335),
        raised = Color(0xFF292E42),
        highest = Color(0xFF3B4261),
        well = Color(0xFF16161E),
        text = Color(0xFFC0CAF5),
        muted = Color(0xFFA9B1D6),
        faint = Color(0xFF8B94BC),
        primary = Color(0xFF7AA2F7),
        primaryDim = Color(0xFF6183BB),
        onPrimary = Color(0xFF1A1B26),
        success = Color(0xFF9ECE6A),
        warning = Color(0xFFE0AF68),
        danger = Color(0xFFF7768E),
        info = Color(0xFF7DCFFF),
        outlineAlpha = 0.48f,
    )

    val GruvboxDark = DeckPalette(
        id = "gruvbox-dark",
        name = "Gruvbox Dark",
        background = Color(0xFF282828),
        surface = Color(0xFF32302F),
        raised = Color(0xFF3C3836),
        highest = Color(0xFF504945),
        well = Color(0xFF1D2021),
        text = Color(0xFFEBDBB2),
        muted = Color(0xFFAFA089),
        faint = Color(0xFFAFA088),
        primary = Color(0xFFFABD2F),
        primaryDim = Color(0xFFD79921),
        onPrimary = Color(0xFF282828),
        success = Color(0xFFB8BB26),
        warning = Color(0xFFFE8019),
        danger = Color(0xFFFC7C6D),
        info = Color(0xFF83A598),
        outlineAlpha = 0.45f,
    )

    val RosePine = DeckPalette(
        id = "rose-pine",
        name = "Rosé Pine",
        background = Color(0xFF191724),
        surface = Color(0xFF1F1D2E),
        raised = Color(0xFF26233A),
        highest = Color(0xFF393552),
        well = Color(0xFF16141F),
        text = Color(0xFFE0DEF4),
        muted = Color(0xFF908CAA),
        faint = Color(0xFF8D89A4),
        primary = Color(0xFFC4A7E7),
        primaryDim = Color(0xFFA78BD0),
        onPrimary = Color(0xFF191724),
        success = Color(0xFF9CCFD8),
        warning = Color(0xFFF6C177),
        danger = Color(0xFFEB6F92),
        info = Color(0xFF3C8FB0),
    )

    val OneDark = DeckPalette(
        id = "one-dark",
        name = "One Dark",
        background = Color(0xFF21252B),
        surface = Color(0xFF282C34),
        raised = Color(0xFF2C313A),
        highest = Color(0xFF3E4451),
        well = Color(0xFF1B1F23),
        text = Color(0xFFABB2BF),
        muted = Color(0xFF9198A6),
        faint = Color(0xFF9198A5),
        primary = Color(0xFF61AFEF),
        primaryDim = Color(0xFF528BCB),
        onPrimary = Color(0xFF21252B),
        success = Color(0xFF98C379),
        warning = Color(0xFFE5C07B),
        danger = Color(0xFFE37981),
        info = Color(0xFF56B6C2),
        outlineAlpha = 0.58f,
    )

    /** Picker order. */
    val all: List<DeckPalette> = listOf(
        Deck,
        GitHubDark,
        GitHubDarkDimmed,
        CatppuccinMocha,
        Dracula,
        Nord,
        TokyoNight,
        GruvboxDark,
        RosePine,
        OneDark,
    )

    private val byIdMap: Map<String, DeckPalette> = all.associateBy { it.id }

    /** The palette for [id], or [Deck] when the id is unknown. */
    fun byId(id: String): DeckPalette = byIdMap[id] ?: Deck
}

/**
 * The palette every token reads. Composables that read a token recompose when
 * this changes. Only the root (see MainActivity) and the theme picker write it.
 */
object DeckPaletteState {
    var current: DeckPalette by mutableStateOf(DeckPalettes.Deck)
}
