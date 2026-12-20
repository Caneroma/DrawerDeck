// Sizes for the Media page, in CSS pixels. Pure: no DOM, so the fit rule is tested in
// web/test/pages/media-layout.test.js. Port of the Android MediaLayout plan. The page reads every
// height and width from this plan, so the drawn page and the plan agree.

import { navMode } from '../ui/nav.js';

export const BOTTOM_NAV_PX = 72;
export const RAIL_WIDTH_PX = 88;

export const MEDIA_LAYOUT = Object.freeze({
  GUTTER_PX: 20,
  VERTICAL_PAD_PX: 8,
  TABLET_MIN_PX: 600,
  ARTWORK_MIN_PX: 120,
  ARTWORK_MAX_HEIGHT_SHARE: 0.44,
  ARTWORK_WIDTH_RESERVE_PX: 48,
  LANDSCAPE_ARTWORK_SHARE: 0.42,
  LANDSCAPE_COLUMN_GAP_PX: 24,
  PLAYER_PILL_PX: 40,
  PLAYER_TEXT_PX: 24,
  TITLE_ARTIST_PX: 50,
  ALBUM_ROW_PX: 22,
  ALBUM_MIN_PORTRAIT_PX: 700,
  ALBUM_MIN_LANDSCAPE_PX: 400,
  SCRUBBER_PX: 68,
  TOUCH_PX: 48,
  PLAY_PX: 72,
  PLAY_TABLET_PX: 80,
  VOLUME_ROW_PX: 56,
  WHEEL_MIN_PX: 120,
  // Two skip buttons (48 px each, 16 px apart), the gap to mute, mute (48), two 12 px gaps and the 48 px percentage.
  INLINE_VOLUME_FIXED_PX: 244,
  TRANSPORT_SLOTS: 4,
  TRANSPORT_GAPS: 4,
  TRANSPORT_GAP_MAX_PX: 16,
  COMPACT_HEIGHT_PX: 600,
  GAP_PX: 12,
  GAP_COMPACT_PX: 8,
  GAP_SPREAD_MAX_PX: 12,
  VOLUME_AIR_PX: 16,
});

const L = MEDIA_LAYOUT;

/** The box the Media page gets for a viewport: the bottom bar or the rail is taken away. */
export function mediaPageBox({ width, height }) {
  const landscape = navMode({ width, height }) === 'rail';
  return landscape
    ? { width: Math.max(0, width - RAIL_WIDTH_PX), height: Math.max(0, height), landscape: true }
    : { width: Math.max(0, width), height: Math.max(0, height - BOTTOM_NAV_PX), landscape: false };
}

export function mediaLayoutPlan({ width, height, landscape, hasSecondaryControls = false, hasMultiplePlayers = false }) {
  const w = Math.max(width, 0);
  const h = Math.max(height, 0);
  const contentWidth = w - 2 * L.GUTTER_PX;
  const contentHeight = h - 2 * L.VERTICAL_PAD_PX;
  const tablet = Math.min(w, h) >= L.TABLET_MIN_PX;
  const play = tablet ? L.PLAY_TABLET_PX : L.PLAY_PX;
  const playerRow = hasMultiplePlayers ? L.PLAYER_PILL_PX : L.PLAYER_TEXT_PX;
  return landscape
    ? landscapePlan(h, contentWidth, contentHeight, play, playerRow, hasSecondaryControls)
    : portraitPlan(w, h, contentWidth, contentHeight, play, playerRow, hasSecondaryControls, tablet);
}

function portraitPlan(width, height, contentWidth, contentHeight, play, playerRow, secondary, tablet) {
  const showSkip = secondary && tablet;
  const showAlbum = contentHeight >= L.ALBUM_MIN_PORTRAIT_PX;
  const info = infoHeight(showAlbum);
  const skipRow = showSkip ? L.TOUCH_PX : 0;
  // Player, artwork, info, scrubber, transport, optional skip row, volume.
  const gaps = (showSkip ? 7 : 6) - 1;
  const baseGap = contentHeight < L.COMPACT_HEIGHT_PX ? L.GAP_COMPACT_PX : L.GAP_PX;
  const fixed = playerRow + info + L.SCRUBBER_PX + play + skipRow + L.VOLUME_ROW_PX;
  // The air under the volume row is reserved first, then the artwork, then the gaps.
  const room = contentHeight - L.VOLUME_AIR_PX;
  const remaining = room - fixed - gaps * baseGap;
  const cap = Math.min(height * L.ARTWORK_MAX_HEIGHT_SHARE, width - L.ARTWORK_WIDTH_RESERVE_PX);
  const artwork = Math.max(Math.min(remaining, cap), L.ARTWORK_MIN_PX);
  const spare = room - fixed - artwork - gaps * baseGap;
  const spread = clamp(spare / gaps, 0, L.GAP_SPREAD_MAX_PX);
  const gap = baseGap + spread;
  // Whatever the gaps cannot take stays under the volume row, not between the rows.
  const leftover = Math.max(spare - spread * gaps, 0);
  const bottomPad = L.VERTICAL_PAD_PX + L.VOLUME_AIR_PX + leftover;
  const used = 2 * L.VERTICAL_PAD_PX + L.VOLUME_AIR_PX + fixed + artwork + gaps * gap;
  return {
    isLandscape: false,
    artworkPx: artwork,
    gapPx: gap,
    bottomPadPx: bottomPad,
    columnGapPx: 0,
    playerRowPx: playerRow,
    showAlbum,
    infoPx: info,
    scrubberPx: L.SCRUBBER_PX,
    playButtonPx: play,
    sideButtonPx: L.TOUCH_PX,
    transportGapPx: transportGap(contentWidth, play),
    showSkipButtons: showSkip,
    volumeInline: false,
    volumeRowPx: L.VOLUME_ROW_PX,
    usedHeightPx: used,
    spareHeightPx: height - used,
  };
}

function landscapePlan(height, contentWidth, contentHeight, play, playerRow, secondary) {
  const gap = contentHeight < L.COMPACT_HEIGHT_PX ? L.GAP_COMPACT_PX : L.GAP_PX;
  const showAlbum = contentHeight >= L.ALBUM_MIN_LANDSCAPE_PX;
  const info = infoHeight(showAlbum);
  // Info, scrubber, transport, skip row, volume: all in separate rows.
  const fullStack = info + L.SCRUBBER_PX + play + L.TOUCH_PX + L.VOLUME_ROW_PX + 4 * gap;
  const fullStackFits = fullStack <= contentHeight;
  // Skip buttons and the volume share one row only when the wheel keeps its minimum width.
  const wheelRoom = contentWidth - L.LANDSCAPE_COLUMN_GAP_PX - L.INLINE_VOLUME_FIXED_PX - L.WHEEL_MIN_PX;
  const inline = secondary && !fullStackFits && wheelRoom >= L.ARTWORK_MIN_PX;
  // The transport row must fit beside the artwork: the artwork gives up width before the buttons do.
  const transportMin = L.TOUCH_PX * L.TRANSPORT_SLOTS + play;
  const transportRoom = contentWidth - L.LANDSCAPE_COLUMN_GAP_PX - transportMin;
  const shareCap = contentWidth * L.LANDSCAPE_ARTWORK_SHARE;
  const widthCap = inline ? Math.min(shareCap, wheelRoom) : shareCap;
  const artworkCap = Math.min(widthCap, transportRoom);
  // The player row sits above the artwork in the left column.
  const artwork = Math.max(Math.min(contentHeight - playerRow - gap, artworkCap), L.ARTWORK_MIN_PX);
  const leftStack = playerRow + gap + artwork;
  const columnWidth = contentWidth - artwork - L.LANDSCAPE_COLUMN_GAP_PX;
  // Without room for the skip row, the skip buttons go before the volume row is squeezed.
  const showSkip = secondary && (inline || fullStackFits);
  const stack = showSkip && !inline ? fullStack : info + L.SCRUBBER_PX + play + L.VOLUME_ROW_PX + 3 * gap;
  const used = Math.max(leftStack, stack) + 2 * L.VERTICAL_PAD_PX;
  return {
    isLandscape: true,
    artworkPx: artwork,
    gapPx: gap,
    bottomPadPx: L.VERTICAL_PAD_PX,
    columnGapPx: L.LANDSCAPE_COLUMN_GAP_PX,
    playerRowPx: playerRow,
    showAlbum,
    infoPx: info,
    scrubberPx: L.SCRUBBER_PX,
    playButtonPx: play,
    sideButtonPx: L.TOUCH_PX,
    transportGapPx: transportGap(columnWidth, play),
    showSkipButtons: showSkip,
    volumeInline: inline,
    volumeRowPx: L.VOLUME_ROW_PX,
    usedHeightPx: used,
    spareHeightPx: height - used,
  };
}

function infoHeight(showAlbum) {
  return L.TITLE_ARTIST_PX + (showAlbum ? L.ALBUM_ROW_PX : 0);
}

// Gap between the five transport items (two toggles, previous, play, next).
function transportGap(rowWidth, play) {
  const free = rowWidth - L.TOUCH_PX * L.TRANSPORT_SLOTS - play;
  return clamp(free / L.TRANSPORT_GAPS, 0, L.TRANSPORT_GAP_MAX_PX);
}

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}
