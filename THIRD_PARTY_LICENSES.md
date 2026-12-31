# Third-party licences

DrawerDeck (called Open Deck in earlier releases) is written and owned by Rijhan Bhatia. The code is dual licensed under the MIT License
(see [LICENSE-MIT](LICENSE-MIT)) or the Apache License, Version 2.0 (see [LICENSE-APACHE](LICENSE-APACHE)),
at your option. This file lists everything else that ships with the project: fonts, the brand and icon
artwork, and the Rust crates compiled into the apps.

## Fonts (SIL Open Font License 1.1)

The full OFL 1.1 text is shipped next to each font set. The copyright lines below are the ones in each
font's name table (name ID 0). The year in the OFL header of each font set may differ by one year.

| Font | Copyright | Licence | Files | Full licence text |
|---|---|---|---|---|
| Funnel Sans | Copyright 2023 The Funnel Project Authors (https://github.com/Dicotype/Funnel) | SIL OFL 1.1 | `packaging/fonts/funnel-sans-v3-latin.ttf`, `packaging/fonts/static/funnel-sans-{400,500,600}.ttf` | [packaging/fonts/OFL-funnelsans.txt](packaging/fonts/OFL-funnelsans.txt) |
| Funnel Display | Copyright 2023 The Funnel Project Authors (https://github.com/Dicotype/Funnel) | SIL OFL 1.1 | `packaging/fonts/funnel-display-v3-latin.ttf`, `packaging/fonts/static/funnel-display-{500,600}.ttf` | [packaging/fonts/OFL-funneldisplay.txt](packaging/fonts/OFL-funneldisplay.txt) |
| Rubik | Copyright 2015 The Rubik Project Authors (https://github.com/googlefonts/rubik) | SIL OFL 1.1 | `packaging/fonts/static/rubik-{400,500}.ttf`, `web/public/fonts/rubik.woff2` | [packaging/fonts/static/OFL-rubik.txt](packaging/fonts/static/OFL-rubik.txt), [web/public/fonts/OFL-rubik.txt](web/public/fonts/OFL-rubik.txt) |
| Martian Mono | Copyright 2020 The Martian Mono Project Authors (https://github.com/evilmartians/mono) | SIL OFL 1.1 | `packaging/fonts/martian-mono-v6-latin.ttf`, `packaging/fonts/static/martian-mono-{400,500}.ttf` | [packaging/fonts/OFL-martianmono.txt](packaging/fonts/OFL-martianmono.txt) |

The desktop window embeds Funnel Sans, Funnel Display, Martian Mono and Rubik. The web client embeds Rubik
only. The packaged apps ship the OFL texts (see the packaging notes at the end of this file).

The `egui` crate bundles its own fonts too, listed under "Fonts bundled inside dependencies" below.

## Brand assets

- The DrawerDeck mark, lockup, wordmark (and the earlier Open Deck ones), and everything generated from them under `packaging/brand/`,
  `docs/brand/` and `web/public/icons/` (the app icons and the size ladder) are the owner's own artwork,
  supplied by Rijhan Bhatia.
- All rights reserved. These assets are not covered by the MIT or Apache-2.0 licences above. You may use
  them to refer to the project (for example to link to it or to show which app you mean), but not to
  imply endorsement or to make a derived product under the DrawerDeck name.

## Icons

- The pictures of the buttons and of the web client's look are Phosphor Icons 2.1.1, under the MIT licence
  (Copyright (c) 2023 Phosphor Icons, text in [packaging/fonts/LICENSE-phosphor.txt](packaging/fonts/LICENSE-phosphor.txt)).
  They are built into `packaging/fonts/drawerdeck-icons.ttf` by `scripts/gen-icon-font.py`, and the names the
  web client and the desktop window use are in `web/public/js/look/icons.js`.
- The small marks in `web/public/js/ui/icons.js` (the full screen buttons and the media transport glyphs) are
  drawn by the project author as plain vector shapes. They are not taken from an icon library. Covered by the
  project's MIT OR Apache-2.0 licence.
- The Windows executable icon and the app icons are the brand artwork above.

- The AI program logos in `web/public/logos/` (`claude.png`, `codex.png`, `opencode.png`, `antigravity.png`) belong to their owners. Claude and Codex: from the icon collection `@lobehub/icons-static-svg` (MIT, 1.107.0). OpenCode: from opencode.ai/brand. Antigravity: from antigravity.google/press. Logos and names belong to their owners. DrawerDeck is not connected with them.

## Screenshots

- `docs/screenshots/*.png` are screenshots of the project's own interface, taken by the author from a test copy
  of the app with example buttons and simulated readings. They show the DrawerDeck UI. Treat them as project
  artwork, under the same terms as the brand assets.

## Fonts bundled inside dependencies

The desktop window links the `egui` crate, which ships its own fonts inside `epaint_default_fonts`
(these are in the binary):

| File | Licence |
|---|---|
| Ubuntu-Light.ttf | Ubuntu Font Licence 1.0 (UFL) |
| Hack-Regular.ttf | MIT (Source Foundry Authors, 2018) |
| NotoEmoji-Regular.ttf | SIL OFL 1.1 |
| emoji-icon-font.ttf | MIT (John Slegers, 2014) |
| egui-icons.ttf (subset of emoji-icon-font) | MIT (John Slegers, 2014) |

## Rust dependencies

Generated from `cargo metadata --format-version 1 --locked` (563 crates, workspace crates excluded). The
licence expression is the one each crate declares in its `Cargo.toml`. Where a crate offers a choice
(for example `Apache-2.0 OR MIT`), the apps may use either option.

### (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 (1)

epaint_default_fonts 0.38.1
### (MIT OR Apache-2.0) AND Unicode-3.0 (2)

unicode-ident 1.0.27, unicode-properties 0.1.5
### 0BSD OR MIT OR Apache-2.0 (1)

adler2 2.0.1
### Apache-2.0 (15)

codespan-reporting 0.13.1, gethostname 1.1.0, gl_generator 0.14.0, glutin 0.32.3, glutin_egl_sys 0.7.1, glutin_glx_sys 0.6.1, glutin_wgl_sys 0.6.1, khronos_api 3.1.0, prost 0.14.6, prost-build 0.14.6, prost-derive 0.14.6, prost-types 0.14.6, sync_wrapper 1.0.3, unicode-general-category 1.1.0, winit 0.30.13
### Apache-2.0 AND ISC (1)

ring 0.17.14
### Apache-2.0 AND MIT (1)

dpi 0.1.2
### Apache-2.0 OR BSL-1.0 (1)

ryu 1.0.23
### Apache-2.0 OR GPL-2.0-only (1)

self_cell 1.3.0
### Apache-2.0 OR ISC OR MIT (3)

hyper-rustls 0.27.11, rustls 0.23.49, rustls-pemfile 2.2.0
### Apache-2.0 OR MIT (63)

atomic-waker 1.1.2, autocfg 1.5.2, base16ct 1.0.0, base64ct 1.8.3, bit-set 0.10.0, bit-vec 0.9.1, cmov 0.5.4, color 0.3.3, concurrent-queue 2.5.0, const-oid 0.10.3, crypto-bigint 0.7.12, ctutils 0.4.9, der 0.8.3, ecdsa 0.17.1, elliptic-curve 0.14.3, equivalent 1.0.3, evdev 0.13.2, fastrand 2.5.0, fearless_simd 1.3.0, fearless_simd_macros 0.1.0, filtra 0.1.1, filtra_core 0.1.1, filtra_kernels 0.1.1, filtra_types 0.1.1, glifo 0.5.0, idna_adapter 1.2.2, indexmap 2.15.0, kurbo 0.13.2, linebender_resource_handle 0.1.1, mdns-sd 0.23.1, nohash-hasher 0.2.0, ntapi 0.4.3, p256 0.14.0, pem-rfc7468 1.0.0, peniko 0.6.1, pin-project 1.2.0, pin-project-internal 1.2.0, pin-project-lite 0.2.19, pkcs8 0.11.0, polling 3.12.0, portable-atomic 1.15.0, portable-atomic-util 0.2.8, primefield 0.14.0, primeorder 0.14.0, resvg 0.51.0, rfc6979 0.6.0, rustc-hash 2.1.5, sec1 0.8.1, serdect 0.4.3, signature 3.0.0, simd_cesu8 1.2.1, simplecss 0.2.2, spki 0.8.1, svgtypes 0.16.2, usvg 0.51.0, utf8_iter 1.1.0, utf8parse 0.2.2, utf_types 1.0.0, uuid 1.29.3, vello_common 0.4.0, vello_cpu 0.4.0, wnaf 0.14.1, zeroize 1.9.2
### Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT (5)

linux-raw-sys 0.12.1, linux-raw-sys 0.4.15, rustix 0.38.44, rustix 1.1.6, wasi 0.11.1+wasi-snapshot-preview1
### Apache-2.0/MIT (2)

flume 0.12.0, rustc-hash 1.1.0
### BSD-2-Clause (1)

arrayref 0.3.9
### BSD-2-Clause OR Apache-2.0 OR MIT (2)

zerocopy 0.8.66, zerocopy-derive 0.8.66
### BSD-3-Clause (3)

subtle 2.6.1, tiny-skia 0.12.0, tiny-skia-path 0.12.0
### BSD-3-Clause OR Apache-2.0 (2)

moxcms 0.8.2, pxfm 0.2.2
### BSD-3-Clause OR MIT OR Apache-2.0 (2)

num_enum 0.7.6, num_enum_derive 0.7.6
### BSL-1.0 (2)

clipboard-win 5.5.0, error-code 3.4.0
### CC0-1.0 OR MIT-0 OR Apache-2.0 (1)

dunce 1.0.5
### CDLA-Permissive-2.0 (1)

webpki-roots 1.0.12
### ISC (3)

libloading 0.8.9, rustls-webpki 0.103.17, untrusted 0.9.0
### ISC AND (Apache-2.0 OR ISC) (1)

aws-lc-rs 1.20.0
### ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) (1)

aws-lc-sys 0.48.0
### MIT (135)

bitvec 1.1.1, block2 0.5.1, block2 0.6.2, bytes 1.12.2, calloop 0.13.0, calloop 0.14.5, calloop-wayland-source 0.3.0, calloop-wayland-source 0.4.2, cfg_aliases 0.2.2, color_quant 1.1.0, crunchy 0.2.4, data-encoding 2.11.1, dispatch 0.2.0, dlib 0.5.3, embed-resource 3.0.12, endi 1.1.1, fax 0.2.7, float-cmp 0.9.0, funty 2.0.0, glutin-winit 0.5.0, harfrust 0.15.0, http-body 1.1.0, http-body-util 0.1.5, hyper 1.13.1, hyper-util 0.1.22, imagesize 0.15.0, libm 0.2.16, libredox 0.1.25, libsqlite3-sys 0.41.0, matchers 0.2.0, memoffset 0.9.1, mio 1.2.6, nix 0.29.0, nom 8.0.0, nu-ansi-term 0.50.3, objc-sys 0.3.5, objc2 0.5.3, objc2 0.6.5, objc2-app-kit 0.2.2, objc2-cloud-kit 0.2.2, objc2-contacts 0.2.2, objc2-core-data 0.2.2, objc2-core-image 0.2.2, objc2-core-location 0.2.2, objc2-encode 4.1.0, objc2-foundation 0.2.2, objc2-foundation 0.3.2, objc2-link-presentation 0.2.2, objc2-metal 0.2.2, objc2-quartz-core 0.2.2, objc2-symbols 0.2.2, objc2-ui-kit 0.2.2, objc2-uniform-type-identifiers 0.2.2, objc2-user-notifications 0.2.2, orbclient 0.3.55, os_pipe 1.2.4, pem 3.0.6, pico-args 0.5.0, protoc-bin-vendored 3.3.0, protoc-bin-vendored-linux-aarch_64 3.3.0, protoc-bin-vendored-linux-ppcle_64 3.3.0, protoc-bin-vendored-linux-s390_64 3.3.0, protoc-bin-vendored-linux-x86_32 3.3.0, protoc-bin-vendored-linux-x86_64 3.3.0, protoc-bin-vendored-macos-aarch_64 3.3.0, protoc-bin-vendored-macos-x86_64 3.3.0, protoc-bin-vendored-win32 3.3.0, quick-xml 0.41.0, radium 0.7.0, redox_syscall 0.4.1, redox_syscall 0.5.18, redox_syscall 0.9.5, redox_users 0.5.3, rgb 0.8.53, rsqlite-vfs 0.2.0, rusqlite 0.44.0, sharded-slab 0.1.7, simd-adler32 0.3.10, slab 0.4.12, smithay-client-toolkit 0.19.2, smithay-client-toolkit 0.20.0, smithay-clipboard 0.7.3, socket-pktinfo 0.4.3, spin 0.9.9, sqlite-wasm-rs 0.7.1, strict-num 0.1.1, strsim 0.11.1, synstructure 0.14.0, sysinfo 0.33.1, tap 1.0.1, tiff 0.11.3, tokio 1.54.2, tokio-macros 2.7.2, tokio-tungstenite 0.30.0, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.45, tracing-attributes 0.1.32, tracing-core 0.1.37, tracing-log 0.2.0, tracing-subscriber 0.3.24, tree_magic_mini 3.2.2, try-lock 0.2.5, uds_windows 1.2.1, valuable 0.1.1, vswhom 0.1.0, vswhom-sys 0.1.3, want 0.3.2, wayland-backend 0.3.17, wayland-client 0.31.15, wayland-csd-frame 0.3.0, wayland-cursor 0.31.14, wayland-protocols 0.32.13, wayland-protocols-experimental 20250721.0.1, wayland-protocols-misc 0.3.12, wayland-protocols-plasma 0.3.12, wayland-protocols-wlr 0.3.12, wayland-scanner 0.31.11, wayland-sys 0.31.11, winnow 1.0.5, winreg 0.56.0, wyz 0.5.1, x11-dl 2.21.0, xcursor 0.3.12, xkbcommon-dl 0.4.2, xml-rs 0.8.29, zbus 6.9.0, zbus_macros 6.9.0, zbus_utils 6.2.0, zcheapstr 1.4.0, zmij 1.0.23, zocket 0.2.1, zruntime 0.2.5
### MIT / Apache-2.0 (1)

cgl 0.3.2
### MIT OR Apache-2.0 (244)

accesskit 0.25.2, ahash 0.8.17, android-activity 0.6.2, android_system_properties 0.1.7, anstream 1.0.1, anstyle 1.0.15, anstyle-parse 1.0.1, anstyle-query 1.1.6, anstyle-wincon 3.0.12, anyhow 1.0.105, arboard 3.7.0, arrayvec 0.7.9, as-raw-xcb-connection 1.0.1, async-trait 0.1.92, base64 0.22.1, base64 0.23.1, bitflags 2.13.2, block-buffer 0.12.3, bumpalo 3.20.4, cc 1.15.0, cfg-if 1.0.5, chacha20 0.10.2, clap 4.6.10, clap_builder 4.6.10, clap_derive 4.6.9, clap_lex 1.1.2, cmake 0.1.58, colorchoice 1.0.6, core-foundation 0.9.4, core-foundation-sys 0.8.7, core-graphics 0.23.2, core-graphics-types 0.1.3, cpubits 0.1.1, cpufeatures 0.3.2, crc32fast 1.5.6, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.2.2, data-url 0.3.2, deranged 0.5.9, digest 0.11.3, dirs 7.0.0, dirs-sys 0.5.0, displaydoc 0.2.7, document-features 0.2.12, ecolor 0.38.1, eframe 0.38.1, egui 0.38.1, egui-wgpu 0.38.1, egui-winit 0.38.1, egui_glow 0.38.1, either 1.19.0, emath 0.38.1, epaint 0.38.1, errno 0.3.15, euclid 0.22.14, fdeflate 0.3.7, find-msvc-tools 0.1.18, fixedbitset 0.5.9, flate2 1.1.11, font-types 0.12.7, form_urlencoded 1.2.3, futures-channel 0.3.34, futures-core 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.4.4, gif 0.14.2, half 2.7.1, hashbrown 0.15.5, hashbrown 0.17.2, hashlink 0.12.3, heck 0.5.0, hermit-abi 0.5.3, hex 0.4.3, hmac 0.13.0, http 1.6.0, httparse 1.10.1, hybrid-array 0.4.16, idna 1.1.0, image 0.25.10, image-webp 0.2.5, ipnet 2.12.3, is_terminal_polyfill 1.70.2, itertools 0.15.0, itoa 1.0.19, jni 0.22.5, jni-macros 0.22.5, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, jobserver 0.1.36, js-sys 0.3.107, lazy_static 1.5.1, libc 0.2.191, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, memmap2 0.9.12, multimap 0.10.1, naga 30.0.2, naga-types 30.0.2, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num-conv 0.2.2, num-traits 0.2.19, once_cell 1.21.4, once_cell_polyfill 1.70.2, ordered-stream 0.2.0, parking_lot 0.12.5, parking_lot_core 0.9.12, percent-encoding 2.3.2, petgraph 0.8.3, pkg-config 0.3.34, png 0.18.1, polycool 0.4.0, powerfmt 0.2.1, ppv-lite86 0.2.21, prettyplease 0.3.0, proc-macro-crate 3.5.0, proc-macro2 1.0.107, profiling 1.0.18, qrcode 0.15.0, quinn 0.11.12, quinn-proto 0.11.19, quinn-udp 0.5.16, quote 1.0.47, rand 0.10.5, rand 0.8.8, rand_chacha 0.3.1, rand_core 0.10.1, rand_core 0.6.4, rand_pcg 0.10.3, rayon 1.12.0, rayon-core 1.13.0, rcgen 0.13.2, read-fonts 0.46.0, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, renderdoc-sys 1.1.0, reqwest 0.12.28, roxmltree 0.21.3, rustc_version 0.4.1, rustls-pki-types 1.16.0, rustversion 1.0.23, scopeguard 1.2.0, semver 1.0.28, serde 1.0.230, serde_core 1.0.230, serde_derive 1.0.230, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 1.1.3, sha1 0.11.0, sha2 0.11.3, shlex 2.0.1, signal-hook-registry 1.4.9, simdutf8 0.1.5, siphasher 1.0.6, skrifa 0.49.0, smallvec 1.16.6, smol_str 0.2.2, socket2 0.6.7, stable_deref_trait 1.2.1, static_assertions 1.1.0, syn 2.0.119, syn 3.0.10, tempfile 3.27.0, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, thread_local 1.1.10, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, tokio-rustls 0.26.6, toml 1.2.3+spec-1.1.0, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.25.22+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, toml_writer 1.2.0+spec-1.1.0, tungstenite 0.30.0, typenum 1.20.1, unicode-segmentation 1.14.0, unicode-width 0.2.3, url 2.5.9, wasm-bindgen 0.2.130, wasm-bindgen-futures 0.4.80, wasm-bindgen-macro 0.2.130, wasm-bindgen-macro-support 0.2.130, wasm-bindgen-shared 0.2.130, web-sys 0.3.107, web-time 1.1.0, weezl 0.1.12, wgpu 30.0.2, wgpu-core 30.0.2, wgpu-core-deps-windows-linux-android 30.0.2, wgpu-hal 30.0.2, wgpu-naga-bridge 30.0.2, wgpu-types 30.0.2, windows 0.101.0, windows 0.57.0, windows-collections 0.101.0, windows-core 0.101.0, windows-core 0.57.0, windows-future 0.101.0, windows-implement 0.101.0, windows-implement 0.57.0, windows-interface 0.101.0, windows-interface 0.57.0, windows-link 0.100.0, windows-link 0.101.0, windows-link 0.2.1, windows-numerics 0.101.0, windows-reference 0.101.0, windows-result 0.1.2, windows-result 0.101.0, windows-strings 0.101.0, windows-sys 0.101.0, windows-sys 0.52.0, windows-sys 0.61.2, windows-targets 0.52.6, windows-threading 0.101.0, windows-time 0.101.0, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.52.6, wl-clipboard-rs 0.9.5, x11rb 0.13.2, x11rb-protocol 0.13.2, yasna 0.5.2
### MIT OR Apache-2.0 OR LGPL-2.1-or-later (1)

r-efi 7.2.0
### MIT OR Apache-2.0 OR Zlib (7)

cursor-icon 1.2.0, glow 0.17.0, lru-slab 0.1.3, raw-window-handle 0.6.2, xkeysym 0.2.1, zune-core 0.5.5, zune-jpeg 0.5.17
### MIT OR BSD-3-Clause (2)

if-addrs 0.15.0, if-addrs 0.16.0
### MIT OR Zlib OR Apache-2.0 (2)

miniz_oxide 0.8.9, miniz_oxide 0.9.1
### MIT/Apache-2.0 (21)

bitflags 1.3.2, downcast-rs 1.2.1, fallible-iterator 0.3.0, fallible-streaming-iterator 0.1.9, ff 0.14.0, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, group 0.14.0, guillotiere 0.7.0, plain 0.2.3, quick-error 2.0.1, scoped-tls 1.0.1, send_wrapper 0.6.0, serde_urlencoded 0.7.1, type-map 0.5.1, vcpkg 0.2.15, version_check 0.9.5, winapi 0.3.9, winapi-i686-pc-windows-gnu 0.4.0, winapi-x86_64-pc-windows-gnu 0.4.0
### MPL-2.0 (1)

option-ext 0.2.0
### Unicode-3.0 (18)

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7
### Unlicense OR MIT (3)

aho-corasick 1.1.5, byteorder-lite 0.1.0, memchr 2.8.4
### Zlib (4)

foldhash 0.1.5, foldhash 0.2.0, slotmap 1.1.1, zlib-rs 0.6.10
### Zlib OR Apache-2.0 OR MIT (9)

bytemuck 1.25.2, bytemuck_derive 1.12.1, dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-io-surface 0.3.2, objc2-ui-kit 0.3.2, tinyvec 1.13.3

## Licences that are not permissive

These are the licence expressions that need a note. Each one is either a weak copyleft licence or a data
licence. Nothing in the project modifies these crates.

- `option-ext 0.2.0`: MPL-2.0 (file-level copyleft). Pulled in by `dirs-sys` through `dirs`, used by
  `deck-host` and `deck-desktop` for the config and data directories. Unmodified; source is on crates.io.
- `self_cell 1.3.0`: `Apache-2.0 OR GPL-2.0-only`. The apps take the Apache-2.0 option.
- `r-efi 7.2.0`: `MIT OR Apache-2.0 OR LGPL-2.1-or-later`. The apps take the MIT or Apache-2.0 option.
- `webpki-roots 1.0.12`: CDLA-Permissive-2.0 (data licence for the root certificate list). Permissive.
- Ubuntu Font Licence 1.0 (`Ubuntu-Light.ttf` in `epaint_default_fonts`): permissive font licence with
  a name-change condition for modified versions. The font is not modified.

No GPL, AGPL or LGPL code is linked as the only option for any crate.

## Packaging

Each release ships the MIT and Apache-2.0 texts, this file and the OFL texts with the app:
the `.deb` and the tarball under `usr/share/doc/deck-host/` and in the tarball root, the AppImage in its
root, and the Windows installer in the install folder.

## Trademarks

"Built with Rust" uses the Rust logo. Rust and the Rust logo are trademarks of the Rust Foundation.
This project is not affiliated with or endorsed by the Rust Foundation.

### Licence texts of the BSD crates

These licences ask for their text beside a built program.

**tiny-skia 0.12.0 and tiny-skia-path 0.12.0**

```text
Copyright (c) 2011 Google Inc. All rights reserved.
Copyright (c) 2020 Yevhenii Reizner All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

**arrayref 0.3.9**

```text
Copyright (c) 2015 David Roundy <roundyd@physics.oregonstate.edu>
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the
   distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

**subtle 2.6.1**

```text
Copyright (c) 2016-2017 Isis Agora Lovecruft, Henry de Valence. All rights reserved.
Copyright (c) 2016-2024 Isis Agora Lovecruft. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

1. Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED
TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A
PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED
TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
