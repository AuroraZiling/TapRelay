# Third-Party Notices

TapRelay includes third-party open source software components.
The copyright ownership of these components belongs to their respective
authors or copyright holders.

This manually maintained file covers code and assets copied, vendored or modified
in this project, and components with special attribution requirements.

## Lucide / Feather icon artwork

- Source: [Lucide](https://github.com/lucide-icons/lucide), including icons derived
  from [Feather](https://github.com/feathericons/feather), supplied by
  [GPUI Kit Assets](https://github.com/longbridge/gpui-kit/tree/v0.11.0) 0.11.0.
- Paths: 54 SVG icons vendored in `crates/taprelay-ui/assets/icons/*.svg`; the ScreenShare path in
  `crates/taprelay-windows/src/overlay.rs` and `crates/taprelay-macos/src/overlay.rs` is drawn natively.
- Modifications: `crates/taprelay-ui/assets/icons/*.svg` are copied from GPUI Kit Assets 0.11.0,
  with `fill="#000000"` changed to `fill="currentColor"` in the four `window-*.svg` caption icons
  and `fill="currentColor"` added to `github.svg` so these icons follow theme colors.
  The native overlays convert the original 24-unit SVG geometry to
  native drawing commands.
- License: ISC for Lucide; MIT for the Feather-derived icons.

```text
ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

---

The following Lucide icons are derived from the Feather project:

airplay, alert-circle, alert-octagon, alert-triangle, aperture, arrow-down-circle, arrow-down-left, arrow-down-right, arrow-down, arrow-left-circle, arrow-left, arrow-right-circle, arrow-right, arrow-up-circle, arrow-up-left, arrow-up-right, arrow-up, at-sign, calendar, cast, check, chevron-down, chevron-left, chevron-right, chevron-up, chevrons-down, chevrons-left, chevrons-right, chevrons-up, circle, clipboard, clock, code, columns, command, compass, corner-down-left, corner-down-right, corner-left-down, corner-left-up, corner-right-down, corner-right-up, corner-up-left, corner-up-right, crosshair, database, divide-circle, divide-square, dollar-sign, download, external-link, feather, frown, hash, headphones, help-circle, info, italic, key, layout, life-buoy, link-2, link, loader, lock, log-in, log-out, maximize, meh, minimize, minimize-2, minus-circle, minus-square, minus, monitor, moon, more-horizontal, more-vertical, move, music, navigation-2, navigation, octagon, pause-circle, percent, plus-circle, plus-square, plus, power, radio, rss, search, server, share, shopping-bag, sidebar, smartphone, smile, square, table-2, tablet, target, terminal, trash-2, trash, triangle, tv, type, upload, x-circle, x-octagon, x-square, x, zoom-in, zoom-out

The MIT License (MIT) (for the icons listed above)

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Catppuccin color palette

- Source: [Catppuccin](https://github.com/catppuccin/catppuccin) (Latte and Macchiato palettes).
- Paths: `crates/taprelay-ui/src/theme.rs`.
- Modifications: `crates/taprelay-ui/src/theme.rs` translates the Catppuccin Latte and Macchiato
  palettes into Rust `Hsla` constants with WCAG AA contrast overrides, Windows 11 Mica shell wash
  alpha tokens, and app-specific semantic accent colors.
- License: MIT.

```text
MIT License

Copyright (c) 2021 Catppuccin

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Velopack installer and updater

- Source: [Velopack 1.3.39-g8d2844f](https://github.com/velopack/velopack/tree/1.3.39-g8d2844f),
  [MIT license](https://github.com/velopack/velopack/blob/1.3.39-g8d2844f/LICENSE).
- Distribution: Velopack's Windows setup, execution stub and updater, and the
  updater in the macOS app bundle. TapRelay rebuilds setup and the updaters
  from unmodified Rust sources with the dependency updates recorded in
  `scripts/velopack-Cargo.lock.patch`. The execution stub comes from the
  matching official vpk package. TapRelay signs the distributed helpers.

```text
Copyright © 2021 Caelan Sayler
Copyright © 2024 Velopack Ltd.

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

## NSH Windows backend

- Source: [`nsh-platform-windows` 0.11.0 at `da903ea38cfd4343dbe0fd47151e7bfbad38563a`](https://github.com/longbridge/nsh/tree/da903ea38cfd4343dbe0fd47151e7bfbad38563a/crates/nsh-platform-windows).
- Copyright 2026 Longbridge <https://longbridge.com>. Licensed under
  [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0); the upstream
  notice is retained in `vendor/nsh-platform-windows/LICENSE-APACHE`.
- Paths: `vendor/nsh-platform-windows/src/`, `build.rs` and `Cargo.toml`.
  The vendored package contains the library and its build script, without
  the upstream examples, standalone tests or their fixtures.
- Modifications: `Cargo.toml` resolves the upstream workspace settings and
  pins NSH dependencies to the same revision as TapRelay. In `src/gfx.rs`,
  Direct3D 11 device creation tries WARP software rendering first and falls
  back to hardware if WARP is unavailable.

## Maintenance

1. Ordinary Cargo dependency additions/updates: no notice entry by default.
2. Copied/vendored code: retain upstream copyright and license notices in the source or
   in this file under the corresponding component; add its source and license status here.
3. Third-party assets, fonts, icons or bundled libraries: retain required notices
   and add an entry where license/attribution requirements apply.
4. Custom, unusual, source-available or attribution-required licenses: review
   individually before use.
5. Binary releases: collect and distribute the licenses/notices
   required by the compiled dependencies, embedded assets and bundled runtimes
   for the actual platform/features. This remains required even though ordinary
   Cargo dependencies are not enumerated here. Under GPLv3, also provide the
   Corresponding Source for the distributed build, including required dependency
   sources and scripts needed to build/install it. GitHub's project-only source
   archive is not automatically a complete Corresponding Source package.
