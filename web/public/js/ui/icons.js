// Icons drawn as 24-unit SVG paths. Ported from the Android vector drawables (ic_tab_*, ic_media_*,
// ic_settings, ic_refresh). Stroke icons use the 1.75 stroke of the Android set; media transport glyphs are filled.
// The SVG is built with DOM calls only (no innerHTML, no inline style), so the CSP stays strict.

export const ICON_PATHS = Object.freeze({
  usage: Object.freeze({ filled: false, paths: Object.freeze([
    'M6,19V13M12,19V6M18,19V10M4,20H20',
  ]) }),
  macros: Object.freeze({ filled: false, paths: Object.freeze([
    'M5.5,4H9A1.5,1.5 0 0 1 10.5,5.5V9A1.5,1.5 0 0 1 9,10.5H5.5A1.5,1.5 0 0 1 4,9V5.5A1.5,1.5 0 0 1 5.5,4Z',
    'M15,4H18.5A1.5,1.5 0 0 1 20,5.5V9A1.5,1.5 0 0 1 18.5,10.5H15A1.5,1.5 0 0 1 13.5,9V5.5A1.5,1.5 0 0 1 15,4Z',
    'M5.5,13.5H9A1.5,1.5 0 0 1 10.5,15V18.5A1.5,1.5 0 0 1 9,20H5.5A1.5,1.5 0 0 1 4,18.5V15A1.5,1.5 0 0 1 5.5,13.5Z',
    'M15,13.5H18.5A1.5,1.5 0 0 1 20,15V18.5A1.5,1.5 0 0 1 18.5,20H15A1.5,1.5 0 0 1 13.5,18.5V15A1.5,1.5 0 0 1 15,13.5Z',
  ]) }),
  media: Object.freeze({ filled: false, paths: Object.freeze([
    'M7,3.5H17A3.5,3.5 0 0 1 20.5,7V17A3.5,3.5 0 0 1 17,20.5H7A3.5,3.5 0 0 1 3.5,17V7A3.5,3.5 0 0 1 7,3.5Z',
    'M10,8.5L15.5,12L10,15.5Z',
  ]) }),
  system: Object.freeze({ filled: false, paths: Object.freeze([
    'M8,6H16A2,2 0 0 1 18,8V16A2,2 0 0 1 16,18H8A2,2 0 0 1 6,16V8A2,2 0 0 1 8,6Z',
    'M10,10H14V14H10Z',
    'M9,4V6M15,4V6M9,18V20M15,18V20M4,9H6M4,15H6M18,9H20M18,15H20',
  ]) }),
  touchpad: Object.freeze({ filled: false, paths: Object.freeze([
    'M6.5,5H17.5A2.5,2.5 0 0 1 20,7.5V16.5A2.5,2.5 0 0 1 17.5,19H6.5A2.5,2.5 0 0 1 4,16.5V7.5A2.5,2.5 0 0 1 6.5,5Z',
    'M4,15H20M12,15V19M12,9.5V9.6',
  ]) }),
  keyboard: Object.freeze({ filled: false, paths: Object.freeze([
    'M5,6H19A2,2 0 0 1 21,8V16A2,2 0 0 1 19,18H5A2,2 0 0 1 3,16V8A2,2 0 0 1 5,6Z',
    'M7,9.5V9.6M10.3,9.5V9.6M13.7,9.5V9.6M17,9.5V9.6M7,12V12.1M10.3,12V12.1M13.7,12V12.1M17,12V12.1M8,14.8H16',
  ]) }),
  settings: Object.freeze({ filled: false, paths: Object.freeze([
    'M10.38,4.985L10.498,2.518L11.498,2.413L12.502,2.413L13.502,2.518L13.62,4.985L14.384,5.206L15.119,5.51L15.815,5.894L17.643,4.233L18.424,4.866L19.134,5.576L19.767,6.357L18.106,8.185L18.49,8.881L18.794,9.616L19.015,10.38L21.482,10.498L21.587,11.498L21.587,12.502L21.482,13.502L19.015,13.62L18.794,14.384L18.49,15.119L18.106,15.815L19.767,17.643L19.134,18.424L18.424,19.134L17.643,19.767L15.815,18.106L15.119,18.49L14.384,18.794L13.62,19.015L13.502,21.482L12.502,21.587L11.498,21.587L10.498,21.482L10.38,19.015L9.616,18.794L8.881,18.49L8.185,18.106L6.357,19.767L5.576,19.134L4.866,18.424L4.233,17.643L5.894,15.815L5.51,15.119L5.206,14.384L4.985,13.62L2.518,13.502L2.413,12.502L2.413,11.498L2.518,10.498L4.985,10.38L5.206,9.616L5.51,8.881L5.894,8.185L4.233,6.357L4.866,5.576L5.576,4.866L6.357,4.233L8.185,5.894L8.881,5.51L9.616,5.206Z',
    'M9,12A3,3 0 1,0 15,12A3,3 0 1,0 9,12Z',
  ]) }),
  refresh: Object.freeze({ filled: false, paths: Object.freeze([
    'M4.952,9.435A7.5,7.5 0 0 1 18.495,8.25M19.53,4.386L18.495,8.25L14.631,7.215',
    'M19.048,14.565A7.5,7.5 0 0 1 5.505,15.75M4.47,19.614L5.505,15.75L9.369,16.785',
  ]) }),
  previous: Object.freeze({ filled: true, paths: Object.freeze([
    'M19,5.5L10,12L19,18.5Z',
    'M8,5.5H5.5V18.5H8Z',
  ]) }),
  next: Object.freeze({ filled: true, paths: Object.freeze([
    'M5,5.5L14,12L5,18.5Z',
    'M16,5.5H18.5V18.5H16Z',
  ]) }),
  play: Object.freeze({ filled: true, paths: Object.freeze([
    'M8,5.5L18.5,12L8,18.5Z',
  ]) }),
  pause: Object.freeze({ filled: true, paths: Object.freeze([
    'M7,5.5H10.5V18.5H7Z',
    'M13.5,5.5H17V18.5H13.5Z',
  ]) }),
  shuffle: Object.freeze({ filled: false, paths: Object.freeze([
    'M4,7H7.5L16.5,17H20',
    'M4,17H7.5L9.8,14.5',
    'M14.2,9.5L16.5,7H20',
    'M17.5,4.5L20,7L17.5,9.5',
    'M17.5,14.5L20,17L17.5,19.5',
  ]) }),
  repeat: Object.freeze({ filled: false, paths: Object.freeze([
    'M7,11V9A3,3 0 0 1 10,6H19',
    'M16.5,3.5L19,6L16.5,8.5',
    'M17,13V15A3,3 0 0 1 14,18H5',
    'M7.5,15.5L5,18L7.5,20.5',
  ]) }),
  repeat_one: Object.freeze({ filled: false, paths: Object.freeze([
    'M7,11V9A3,3 0 0 1 10,6H19',
    'M16.5,3.5L19,6L16.5,8.5',
    'M17,13V15A3,3 0 0 1 14,18H5',
    'M7.5,15.5L5,18L7.5,20.5',
    'M11.3,10.2L12.4,9.4V14.6',
  ]) }),
  volume: Object.freeze({ filled: false, paths: Object.freeze([
    'M4,9.5H7.5L12,6V18L7.5,14.5H4Z',
    'M15.5,9.2A3.8,3.8 0 0 1 15.5,14.8',
    'M18,6.8A7.2,7.2 0 0 1 18,17.2',
  ]) }),
  volume_off: Object.freeze({ filled: false, paths: Object.freeze([
    'M4,9.5H7.5L12,6V18L7.5,14.5H4Z',
    'M16,9.5L21,14.5',
    'M21,9.5L16,14.5',
  ]) }),
  music: Object.freeze({ filled: false, paths: Object.freeze([
    'M9,17.5V6L19,4V15.5',
    'M4,17.5A2.5,2.5 0 1 0 9,17.5A2.5,2.5 0 1 0 4,17.5Z',
    'M14,15.5A2.5,2.5 0 1 0 19,15.5A2.5,2.5 0 1 0 14,15.5Z',
  ]) }),
  enter_full: Object.freeze({ filled: false, paths: Object.freeze([
    'M4 9V4h5',
    'M20 9V4h-5',
    'M4 15v5h5',
    'M20 15v5h-5',
  ]) }),
  exit_full: Object.freeze({ filled: false, paths: Object.freeze([
    'M9 4v5H4',
    'M15 4v5h5',
    'M9 20v-5H4',
    'M15 20v-5h5',
  ]) }),
  chevron_down: Object.freeze({ filled: false, paths: Object.freeze([
    'M7 10l5 5 5-5',
  ]) }),
  chevron_right: Object.freeze({ filled: false, paths: Object.freeze([
    'M10 7l5 5-5 5',
  ]) }),
  chevron_left: Object.freeze({ filled: false, paths: Object.freeze([
    'M14 7l-5 5 5 5',
  ]) }),
  check: Object.freeze({ filled: false, paths: Object.freeze([
    'M5 12.5l4.5 4.5L19 7.5',
  ]) }),
  close: Object.freeze({ filled: false, paths: Object.freeze([
    'M6 6l12 12M18 6L6 18',
  ]) }),
  home: Object.freeze({ filled: false, paths: Object.freeze([
    'M4 11l8-6.5 8 6.5',
    'M6.5 9.8V19h11V9.8',
  ]) }),
});

