package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver

// Ink canvas and layered surfaces. Depth comes from tone, not outlines.
val DeckBackground = Color(0xFF0B0C0A)
val DeckSurface = Color(0xFF151613)
val DeckSurfaceRaised = Color(0xFF1C1D19)
val DeckSurfaceHighest = Color(0xFF262721)
/** Recessed well used for inputs, inset lists and terminal output. */
val DeckSurfaceWell = Color(0xFF0D0E0B)

// Hairline separation (cream at low alpha) instead of heavy borders.
val DeckHairline = Color(0x1AF3F1E8)
val DeckHairlineStrong = Color(0x33F3F1E8)

// Text.
val DeckText = Color(0xFFF3F1E8)
val DeckMuted = Color(0xFFA3A599)
val DeckFaintMuted = Color(0xFF8A8C80)

/**
 * Outline for low emphasis actions: cream text at 40 percent alpha. Derived, so a theme can recolour it.
 * 34 percent fell to 2.83:1 on the ink background, below the 3:1 non-text rule.
 */
val DeckOutline: Color = DeckText.copy(alpha = 0.40f)

/** Opaque equivalent of [DeckOutline] over [surface], for checks that need a solid colour. */
fun DeckOutlineOnSurface(surface: Color): Color = DeckOutline.compositeOver(surface)

// One lime accent for "act here" and "live" only, plus quiet semantic tones.
val DeckPrimary = Color(0xFFDAFA9C)
val DeckPrimaryDim = Color(0xFFB8D67E)
val DeckOnPrimary = Color(0xFF0B0C0A)

val DeckSuccess = Color(0xFF4ADE80)
val DeckWarning = Color(0xFFFBBF24)
val DeckDanger = Color(0xFFF87171)
val DeckInfo = Color(0xFF60A5FA)

// Ink-based scrims for camera overlays and sheets.
val DeckScrim = Color(0xCC0B0C0A)
val DeckSheetScrim = Color(0xB30B0C0A)
