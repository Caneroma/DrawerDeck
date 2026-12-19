package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color

// Core canvas and layered surfaces. Depth comes from tone, not outlines.
val DeckBackground = Color(0xFF0A0F14)
val DeckSurface = Color(0xFF121A22)
val DeckSurfaceRaised = Color(0xFF1B2630)
val DeckSurfaceHighest = Color(0xFF24313D)
/** Recessed well used for inputs, inset lists and terminal output. */
val DeckSurfaceWell = Color(0xFF0D141B)

// Hairline separation (white at low alpha) instead of heavy borders.
val DeckHairline = Color(0x14FFFFFF)
val DeckHairlineStrong = Color(0x26FFFFFF)

// Text.
val DeckText = Color(0xFFE6EDF3)
val DeckMuted = Color(0xFF8B9AA8)
val DeckFaintMuted = Color(0xFF6F7F8E)

// One signal accent (teal), plus quiet semantic tones.
val DeckPrimary = Color(0xFF5EEAD4)
val DeckPrimaryDim = Color(0xFF2BB8A6)
val DeckPrimarySoft = Color(0x245EEAD4)
val DeckOnPrimary = Color(0xFF041311)

val DeckSuccess = Color(0xFF4ADE80)
val DeckSuccessSoft = Color(0x1F4ADE80)
val DeckWarning = Color(0xFFFBBF24)
val DeckWarningSoft = Color(0x1FFBBF24)
val DeckDanger = Color(0xFFF87171)
val DeckDangerSoft = Color(0x1FF87171)
val DeckInfo = Color(0xFF60A5FA)
val DeckInfoSoft = Color(0x1F60A5FA)

// Translucent scrim for camera overlays and sheets.
val DeckScrim = Color(0xCC070B10)
val DeckSheetScrim = Color(0xB3000000)
