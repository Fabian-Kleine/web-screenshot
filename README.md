# website-screenshot

A small standalone tool for high resolution website screenshots. It drives a headless
Chrome or Edge that is already installed on your machine and serves a simple UI in your
browser. Everything runs locally, so there are no request timeouts.

## Run

```powershell
cargo run --release
```

Or build once and run the single executable (the UI is embedded):

```powershell
cargo build --release
.\target\release\website-screenshot.exe
```

It starts a server on http://127.0.0.1:4417 and opens the UI in your browser.

| Env var       | Default        | Purpose                                         |
| ------------- | -------------- | ----------------------------------------------- |
| `PORT`        | `4417`         | Port to listen on (always bound to 127.0.0.1)   |
| `CHROME_PATH` | auto detected  | Chrome / Edge / Chromium executable to use      |
| `NO_OPEN`     | unset          | Set to skip opening the browser on start        |

## Features

- Device presets (desktop, desktop HD, laptop, tablet, iPhone, Android) or a custom
  viewport, 1x to 4x pixel ratio, PNG / JPEG / WebP, light or dark color scheme.
- Full page captures. Pages taller than Chrome's 16,384 px single capture limit are
  stitched from tiles, up to 65,535 px tall for PNG and JPEG (WebP is capped at
  16,383 px by the format itself).
- Configurable load timeout (5 to 600 s). If a page never finishes loading, whatever has
  rendered is captured and a warning is returned.
- Works with `localhost` and private network URLs, so you can capture your own dev
  servers. The server itself only listens on 127.0.0.1.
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
