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
- Paths: icons embedded by `gpui_kit::assets::AllAssets`; the ScreenShare path in
  `crates/taprelay-windows/src/overlay.rs` is drawn with Direct2D.
- Modifications: the overlay converts the original 24-unit SVG geometry to native drawing commands.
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

## GPUI Windows backend

- Source: [`gpui-pre-windows` 0.3.14](https://crates.io/crates/gpui-pre-windows/0.3.14),
  a snapshot of Zed's `gpui_windows` at
  [`f126950f9d3b62666f97437ae5d4ccac2272c4db`](https://github.com/zed-industries/zed/tree/f126950f9d3b62666f97437ae5d4ccac2272c4db/crates/gpui_windows).
- Path: `vendor/gpui-pre-windows/`.
- License: Apache-2.0; the upstream license is retained in
  `vendor/gpui-pre-windows/LICENSE-APACHE`.
- Modifications: renderer adapter metadata is obtained from the created D3D11
  device instead of the requested adapter, so `Window::gpu_specs()` reports the
  actual software-rendering state after an external override. Device creation
  uses WARP software rendering by default instead of enumerating hardware
  adapters, with no configuration switch. Feature checks and shaders are
  unchanged. Regression tests cover default WARP creation and actual-device
  metadata.

## Velopack installer and updater

- Source: [Velopack 1.2.161](https://github.com/velopack/velopack/tree/1.2.161),
  [MIT license](https://github.com/velopack/velopack/blob/1.2.161/LICENSE).
- Distribution: Velopack's Windows setup, execution stub and updater, and the
  updater in the macOS app bundle. These helpers are packaged and signed for
  TapRelay; their source code is unmodified.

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
