package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver

// Every token reads the active palette (see Palettes.kt). Names and call sites are unchanged.
// Reads happen during composition or draw, so screens recompose when the theme changes.

// Ink canvas and layered surfaces. Depth comes from tone, not outlines.
val DeckBackground: Color get() = DeckPaletteState.current.background
val DeckSurface: Color get() = DeckPaletteState.current.surface
val DeckSurfaceRaised: Color get() = DeckPaletteState.current.raised
val DeckSurfaceHighest: Color get() = DeckPaletteState.current.highest

/** Recessed well used for inputs, inset lists and terminal output. */
val DeckSurfaceWell: Color get() = DeckPaletteState.current.well

// Hairline separation (text at low alpha) instead of heavy borders.
val DeckHairline: Color get() = DeckPaletteState.current.hairline
val DeckHairlineStrong: Color get() = DeckPaletteState.current.hairlineStrong

// Text.
val DeckText: Color get() = DeckPaletteState.current.text
val DeckMuted: Color get() = DeckPaletteState.current.muted
val DeckFaintMuted: Color get() = DeckPaletteState.current.faint

/**
 * Outline for low emphasis actions: text at 40 percent alpha. Each theme's
 * outline is checked against the 3:1 non-text rule.
 */
val DeckOutline: Color get() = DeckPaletteState.current.outline

/** Opaque equivalent of [DeckOutline] over [surface], for checks that need a solid colour. */
fun DeckOutlineOnSurface(surface: Color): Color = DeckOutline.compositeOver(surface)

// One accent for "act here" and "live" only, plus quiet semantic tones.
val DeckPrimary: Color get() = DeckPaletteState.current.primary
val DeckPrimaryDim: Color get() = DeckPaletteState.current.primaryDim
val DeckOnPrimary: Color get() = DeckPaletteState.current.onPrimary

/** Accent as text or icon colour. Equals [DeckPrimary] unless the accent is too dim as a label. Fills stay on [DeckPrimary]. */
val DeckAccentLabel: Color get() = DeckPaletteState.current.accentLabel

val DeckSuccess: Color get() = DeckPaletteState.current.success
val DeckWarning: Color get() = DeckPaletteState.current.warning
val DeckDanger: Color get() = DeckPaletteState.current.danger
val DeckInfo: Color get() = DeckPaletteState.current.info

// Scrims for camera overlays and sheets, derived from the background.
val DeckScrim: Color get() = DeckPaletteState.current.scrim
val DeckSheetScrim: Color get() = DeckPaletteState.current.sheetScrim
