import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mediaLayoutPlan, mediaPageBox, BOTTOM_NAV_PX, RAIL_WIDTH_PX } from '../../public/js/pages/media-layout.js';

// The sizes the app is built for (the Android MediaLayoutTest list), portrait and landscape.
const PORTRAIT = [[320, 568], [360, 640], [411, 891], [360, 792], [600, 960]];
const LANDSCAPE = [[568, 320], [640, 360], [891, 411], [792, 360], [960, 600]];
const ALL = [...PORTRAIT.map((s) => ({ size: s, landscape: false })), ...LANDSCAPE.map((s) => ({ size: s, landscape: true }))];

function planFor([width, height], landscape, { secondary = false, multiple = false } = {}) {
  return mediaLayoutPlan({ width, height, landscape, hasSecondaryControls: secondary, hasMultiplePlayers: multiple });
}

// The box the page really gets: the bottom bar takes the height in portrait, the rail the width in landscape.
function boxFor([w, h], landscape) {
  return landscape ? { width: w - RAIL_WIDTH_PX, height: h } : { width: w, height: h - BOTTOM_NAV_PX };
}

test('the page box is the viewport minus the bottom bar in portrait and minus the rail in landscape', () => {
  assert.deepEqual(mediaPageBox({ width: 390, height: 844 }), { width: 390, height: 844 - BOTTOM_NAV_PX, landscape: false });
  assert.deepEqual(mediaPageBox({ width: 844, height: 390 }), { width: 844 - RAIL_WIDTH_PX, height: 390, landscape: true });
});

test('every listed size fits one screen with no scrolling, with every option combination', () => {
  for (const { size, landscape } of ALL) {
    const box = boxFor(size, landscape);
    for (const secondary of [false, true]) {
      for (const multiple of [false, true]) {
        const plan = planFor([box.width, box.height], landscape, { secondary, multiple });
        assert.ok(plan.usedHeightPx <= box.height + 0.01, `${size} landscape=${landscape} s=${secondary} m=${multiple} used=${plan.usedHeightPx} box=${box.height}`);
        assert.ok(plan.spareHeightPx >= -0.01, `spare negative at ${size}`);
      }
    }
  }
});

test('the Android sizes also fit when the whole viewport is the page (no nav), as the Android test runs them', () => {
  for (const { size, landscape } of ALL) {
    for (const secondary of [false, true]) {
      for (const multiple of [false, true]) {
        const plan = planFor(size, landscape, { secondary, multiple });
        assert.ok(plan.usedHeightPx <= size[1] + 0.01, `${size} landscape=${landscape} used=${plan.usedHeightPx}`);
      }
    }
  }
});

test('the transport row never overflows its column in landscape', () => {
  for (const { size, landscape } of ALL.filter((entry) => entry.landscape)) {
    const box = boxFor(size, true);
    const plan = planFor([box.width, box.height], true, { secondary: true });
    const contentWidth = box.width - 2 * 20;
    const columnWidth = contentWidth - plan.artworkPx - 24;
    const needed = 48 * 4 + plan.playButtonPx;
    assert.ok(needed <= columnWidth + 0.01, `transport ${needed} in ${columnWidth} at ${size}`);
  }
});

test('the full-screen phone sizes from the Android test keep their numbers', () => {
  // 320 x 568 with several players: the artwork takes what the stack leaves.
  const small = planFor([320, 568], false, { multiple: true });
  assert.ok(Math.abs(small.artworkPx - 210) < 0.5, `artwork ${small.artworkPx}`);
  assert.ok(Math.abs(small.spareHeightPx) < 0.5);
  // The play button is 72 on phones and 80 on tablets.
  assert.equal(planFor([360, 792], false).playButtonPx, 72);
  assert.equal(planFor([600, 960], false).playButtonPx, 80);
  assert.equal(planFor([640, 360], true).playButtonPx, 72);
});

test('portrait artwork is at most 44 percent of the height and the width minus 48, and at least 120', () => {
  for (const size of PORTRAIT) {
    const box = boxFor(size, false);
    for (const multiple of [false, true]) {
      const plan = planFor([box.width, box.height], false, { multiple });
      assert.ok(plan.artworkPx <= box.height * 0.44 + 0.01, `height cap at ${box.height}`);
      assert.ok(plan.artworkPx <= box.width - 48 + 0.01, `width cap at ${box.width}`);
      assert.ok(plan.artworkPx >= 120 - 0.01, `minimum at ${box.width}x${box.height}`);
    }
  }
});

test('the artwork share in landscape stays within 42 percent of the content width and the height', () => {
  for (const size of LANDSCAPE) {
    const box = boxFor(size, true);
    const plan = planFor([box.width, box.height], true);
    assert.ok(plan.artworkPx <= (box.width - 40) * 0.42 + 0.01);
    assert.ok(plan.artworkPx <= box.height - 16 + 0.01);
  }
});

test('skip buttons need seek support and room, and the album line needs height', () => {
  assert.equal(planFor([360, 792], false, { secondary: true }).showSkipButtons, false);
  assert.equal(planFor([600, 960], false, { secondary: true }).showSkipButtons, true);
  assert.equal(planFor([640, 360], true, { secondary: true }).showSkipButtons, true);
  assert.equal(planFor([640, 360], true, { secondary: false }).showSkipButtons, false);
  assert.equal(planFor([360, 640], false).showAlbum, false);
  assert.equal(planFor([360, 792], false).showAlbum, true);
});

test('the volume row is 56 px in every layout', () => {
  for (const { size, landscape } of ALL) {
    for (const secondary of [false, true]) {
      assert.equal(planFor(size, landscape, { secondary }).volumeRowPx, 56);
    }
  }
});

test('the wheel keeps 120 px when it shares a landscape row with the skip buttons', () => {
  for (const { size, landscape } of ALL.filter((entry) => entry.landscape)) {
    const box = boxFor(size, true);
    const plan = planFor([box.width, box.height], true, { secondary: true });
    if (!plan.volumeInline) continue;
    const contentWidth = box.width - 40;
    const wheel = contentWidth - plan.artworkPx - 24 - 244;
    assert.ok(wheel >= 120 - 0.01, `wheel ${wheel} at ${size}`);
  }
});

test('landscape with too little height drops the skip buttons before the page would scroll', () => {
  const plan = planFor([500, 300], true, { secondary: true });
  assert.equal(plan.volumeInline, false);
  assert.equal(plan.showSkipButtons, false);
  assert.ok(plan.usedHeightPx <= 300 + 0.01);
});

test('portrait keeps 24 px of air under the volume row before any spare height goes there', () => {
  for (const size of PORTRAIT) {
    const box = boxFor(size, false);
    const plan = planFor([box.width, box.height], false, { multiple: true });
    assert.ok(plan.bottomPadPx >= 8 + 16 - 0.01);
  }
});

test('the gaps spread spare height but stay between 8 and 24 px', () => {
  const plan = planFor([411, 819], false, { multiple: true });
  assert.ok(plan.gapPx >= 12 - 0.01);
  assert.ok(plan.gapPx <= 24 + 0.01);
});

test('a player row is a 40 px pill only with several players, and 24 px otherwise', () => {
  assert.equal(planFor([360, 640], false, { multiple: true }).playerRowPx, 40);
  assert.equal(planFor([360, 640], false, { multiple: false }).playerRowPx, 24);
});

test('negative or missing sizes never produce a negative plan', () => {
  const plan = mediaLayoutPlan({ width: -5, height: 0, landscape: false, hasSecondaryControls: true, hasMultiplePlayers: true });
  assert.ok(plan.artworkPx >= 120);
  assert.equal(plan.volumeRowPx, 56);
});
