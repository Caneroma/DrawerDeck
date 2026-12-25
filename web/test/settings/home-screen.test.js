import { test } from 'node:test';
import assert from 'node:assert/strict';
import { homeScreenWay, watchHomeScreen, HOME_GUIDES, HOME_NOTES } from '../../public/js/settings/home-screen.js';

const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1';
const IPAD_DESKTOP = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15';
const ANDROID_PHONE = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Mobile Safari/537.36';
const ANDROID_TABLET = 'Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36';
const CHROME_PC = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36';

test('home screen: an iPhone and an iPad get the Apple guide, and an iPad that says Macintosh is told by its touch points', () => {
  assert.equal(homeScreenWay({ userAgent: IPHONE, maxTouchPoints: 5 }), 'apple');
  assert.equal(homeScreenWay({ userAgent: IPAD_DESKTOP, maxTouchPoints: 5 }), 'apple');
});

test('home screen: every other phone or tablet gets the Android guide', () => {
  assert.equal(homeScreenWay({ userAgent: ANDROID_PHONE, maxTouchPoints: 5 }), 'android');
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET, maxTouchPoints: 5 }), 'android');
});

test('home screen: a PC browser has no row, also a Mac without touch', () => {
  assert.equal(homeScreenWay({ userAgent: CHROME_PC, maxTouchPoints: 0 }), 'none');
  assert.equal(homeScreenWay({ userAgent: IPAD_DESKTOP, maxTouchPoints: 0 }), 'none');
});

test('home screen: an installed or standalone page has no row', () => {
  assert.equal(homeScreenWay({ userAgent: ANDROID_PHONE, maxTouchPoints: 5, standalone: true }), 'none');
  assert.equal(homeScreenWay({ userAgent: IPHONE, maxTouchPoints: 5, standalone: true }), 'none');
});

test('home screen: a phone or tablet whose browser offered the install gets the prompt, and only then', () => {
  assert.equal(homeScreenWay({ userAgent: ANDROID_PHONE, maxTouchPoints: 5, prompted: true }), 'prompt');
  assert.equal(homeScreenWay({ userAgent: CHROME_PC, maxTouchPoints: 0, prompted: true }), 'none');
});

test('home screen: each guide has its steps, the Apple one with the Share sign on the first', () => {
  assert.equal(HOME_GUIDES.android.length, 3);
  assert.equal(HOME_GUIDES.apple.length, 3);
  assert.equal(HOME_GUIDES.apple[0][0], 'Tap the Share sign');
  assert.match(HOME_GUIDES.apple[0][1], /<svg/);
});

test('home screen: the Android guide uses the words of Chrome\'s menu, and one soft line says what some browsers call it', () => {
  assert.deepEqual(HOME_GUIDES.android.map(([words]) => words), [
    'Tap the three dots beside the address',
    'Tap "Install and create shortcut"',
    'Tap "Create shortcut", then "Add"',
  ]);
  assert.equal(HOME_NOTES.android, 'Some browsers call it "Add to Home screen".');
  assert.equal(HOME_NOTES.apple, undefined);
});

// Chrome on many Android tablets asks for the desktop site: the user agent then says Linux, not Android.
const ANDROID_TABLET_DESKTOP_SITE = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36';
const CHROME_OS = 'Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36';

test('home screen: an Android tablet that asks for the desktop site is told by its finger, and gets the prompt when offered', () => {
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 5, coarse: true }), 'android');
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 5, coarse: true, prompted: true }), 'prompt');
});

test('home screen: a Linux PC has no row, with no touch screen, with a touch screen used by a mouse, or on Chrome OS', () => {
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 0, coarse: false }), 'none');
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 10, coarse: false }), 'none');
  assert.equal(homeScreenWay({ userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 0, coarse: true }), 'none');
  assert.equal(homeScreenWay({ userAgent: CHROME_OS, maxTouchPoints: 5, coarse: true }), 'none');
});

test('home screen: watchHomeScreen reads the main pointer once, at load', () => {
  const window = (coarse) => ({
    navigator: { userAgent: ANDROID_TABLET_DESKTOP_SITE, maxTouchPoints: 5 },
    matchMedia: (q) => ({ matches: q === '(pointer: coarse)' && coarse }),
    addEventListener() {},
  });
  assert.equal(watchHomeScreen(window(true)).way(), 'android');
  assert.equal(watchHomeScreen(window(false)).way(), 'none');
});
