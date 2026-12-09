# Web Screenshot

A small desktop app for high resolution website screenshots. It drives a headless Chrome
or Edge that is already installed on your machine, and everything runs locally, so there
are no request timeouts.

## Run

```powershell
cargo run --release
```

Or build once and use the single executable (the UI is embedded):

```powershell
cargo build --release
.\target\release\web-screenshot.exe
```

The app opens in its own window (WebView2 on Windows, which ships with Windows 10 and 11).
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
