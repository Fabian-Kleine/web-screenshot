# Web Screenshot

A small desktop app for high resolution website screenshots. It drives a headless Chrome
or Edge that is already installed on your machine, and everything runs locally, so there
are no request timeouts.

## Layout

| Folder    | What it is                                                                          |
| --------- | ----------------------------------------------------------------------------------- |
| `src/`    | The Rust app: capture engine, local HTTP API and (on Windows) the WebView window     |
| `web/`    | The Windows UI: React + [swiftcn](https://github.com/Fabian-Kleine/swiftcn) components, built into one HTML file that the binary embeds |
| `macos/`  | The native macOS app in SwiftUI. It runs the Rust binary as a hidden capture backend |

## Windows

Build the UI first (it is embedded into the executable), then the app:

```powershell
cd web; pnpm install; pnpm build; cd ..
cargo build --release
.\target\release\web-screenshot.exe
```

While working on the UI, run `web-screenshot --serve` and `pnpm dev` in `web/`: Vite proxies
`/api` to the server on port 4417.

## macOS

```sh
macos/build-app.sh          # builds web/, the Rust backend and the SwiftUI app
open "macos/build/Web Screenshot.app"
```

The app needs macOS 26 or later. It starts `web-screenshot --serve --stdin-lifeline` from inside
its bundle on a free port; the backend exits when the app quits (or crashes). For development,
`cargo build --release` once and then `cd macos && swift run`: the app finds the backend in
`target/`, or wherever `WEB_SCREENSHOT_BACKEND` points. Settings are kept in the app's
preferences; save, copy, share and drag out work like in any Mac app.

## Icons and builds

The macOS icon is the Icon Composer file `macos/Support/AppIcon.icon`, compiled by `actool`
into the bundle. Windows uses `assets/icon.ico` for the executable and `assets/icon-256.png` for
the window; `assets/icon.png` is the 1024 px source.

GitHub Actions (`.github/workflows/build.yml`) builds `web-screenshot.exe` and the zipped macOS
app on every push and pull request, as workflow artifacts. Pushing a `v*` tag also publishes
both on a GitHub release. The macOS app is only ad-hoc signed, so after downloading it run
`xattr -dr com.apple.quarantine "Web Screenshot.app"` (or right-click it and choose Open).

On Windows the app opens in its own window (WebView2, which ships with Windows 10 and 11).
Save asks where to put the file and offers to show it in Explorer afterwards. Settings are
remembered in `%LOCALAPPDATA%\web-screenshot`.

### API only

```powershell
.\target\release\web-screenshot.exe --serve
```

Runs just the HTTP server on http://127.0.0.1:4417 (change with the `PORT` env var) without
a window. The UI is also available in a regular browser at that address.

| Env var       | Default        | Purpose                                         |
| ------------- | -------------- | ----------------------------------------------- |
| `CHROME_PATH` | auto detected  | Chrome / Edge / Chromium executable to use      |
| `PORT`        | `4417`         | Port for `--serve` (always bound to 127.0.0.1)  |

## Features

- Device presets (desktop, desktop HD, laptop, tablet, iPhone, Android) or a custom
  viewport, 1x to 4x pixel ratio, PNG / JPEG / WebP, light or dark color scheme.
- Full page captures. Pages taller than Chrome's 16,384 px single capture limit are
  stitched from tiles, up to 65,535 px tall for PNG and JPEG (WebP is capped at
  16,383 px by the format itself).
- Configurable load timeout (5 to 600 s). If a page never finishes loading, whatever has
  rendered is captured and a warning is shown.
- Works with `localhost` and private network URLs, so you can capture your own dev
  servers. The internal server only listens on 127.0.0.1.
- Every capture runs in a fresh browser context (no shared cookies or storage).

## API

```
GET  /api/screenshot?url=example.com&device=mobile&format=png&scale=3
POST /api/screenshot  { "url": "example.com", "device": "desktop", "fullPage": true }
```

`url`, `device` (desktop, desktop-hd, laptop, tablet, mobile, android, custom), `width`,
`height`, `scale` (1 to 4), `mobile`, `touch`, `format` (png, jpeg, webp), `quality`,
`fullPage`, `colorScheme` (light, dark), `delay` (ms), `timeout` (s), `download`.

Response headers: `x-image-width`, `x-image-height`, `x-capture-ms`, `x-file-name` and,
when relevant, `x-warning`.
