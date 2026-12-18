<p align="center">
  <img src="assets/icon.png" alt="Web Screenshot icon" width="96" height="96">
</p>

<h1 align="center">Web Screenshot</h1>

<p align="center">
  <a href="https://github.com/Fabian-Kleine/web-screenshot/actions/workflows/build.yml"><img src="https://github.com/Fabian-Kleine/web-screenshot/actions/workflows/build.yml/badge.svg" alt="Build"></a>
</p>

A small desktop app for high resolution website screenshots. It drives a headless Chrome
or Edge that is already installed on your machine, and everything runs locally, so there
are no request timeouts.

Online screenshot services cap page height, time out on slow sites and cannot reach your
`localhost`. This runs the browser you already have, so none of that applies.

## Why it needs Chrome or Edge

The app does not bundle a browser. It starts the Chrome, Edge or Chromium that is already
installed, controls it over the DevTools protocol and opens every capture in a fresh browser
context, so no cookies or storage are shared between shots. That keeps the download small and
the output identical to what that browser renders.

If the browser is not found automatically, point `CHROME_PATH` at it (see
[Environment](#environment)).

## Download

Grab the latest [release](https://github.com/Fabian-Kleine/web-screenshot/releases).
Each one ships two builds:

| Asset | Platform | Needs |
| --- | --- | --- |
| `web-screenshot.exe` | Windows | Chrome or Edge, and WebView2 (ships with Windows 10 and 11) |
| `web-screenshot-macos.zip` | macOS 26 or later | Chrome or Edge |

Builds of untagged commits are also attached to every
[Actions run](https://github.com/Fabian-Kleine/web-screenshot/actions/workflows/build.yml)
as artifacts, though GitHub only lets signed-in users download those.

## Install

There is no installer. Both builds run in place.

- **Windows:** run `web-screenshot.exe`. The app opens in its own window. Save asks where to
  put the file and offers to show it in Explorer afterwards.
- **macOS:** unzip and open `Web Screenshot.app`. Save, copy, share and drag out work like in
  any Mac app.

The macOS app is only ad-hoc signed, so Gatekeeper will complain after a download. Run
`xattr -dr com.apple.quarantine "Web Screenshot.app"`, or right-click the app and choose
*Open*. Or build it yourself with the commands below.

## Features

* **Device presets** for desktop, desktop HD, laptop, tablet, iPhone and Android, or a custom
  viewport. Pixel ratio from 1x to 4x, PNG, JPEG or WebP output, light or dark color scheme.
* **Full page captures.** Pages taller than Chrome's 16,384 px single capture limit are
  stitched from tiles, up to 65,535 px tall for PNG and JPEG. WebP is capped at 16,383 px by
  the format itself.
* **Load timeout** from 5 to 600 s. If a page never finishes loading, whatever has rendered is
  captured and a warning is shown.
* **Local and private URLs.** `localhost` and private network addresses work, so you can
  capture your own dev servers.
* **Clean sessions.** Every capture runs in a fresh browser context.

## API only

```
web-screenshot --serve
```

Runs just the HTTP server on http://127.0.0.1:4417 without a window. The UI is also available
in a regular browser at that address. The server is always bound to `127.0.0.1`, so it is not
reachable from other machines.

### Endpoints

```
GET  /api/screenshot?url=example.com&device=mobile&format=png&scale=3
POST /api/screenshot  { "url": "example.com", "device": "desktop", "fullPage": true }
```

| Parameter | Values |
| --- | --- |
| `url` | The page to capture |
| `device` | `desktop`, `desktop-hd`, `laptop`, `tablet`, `mobile`, `android`, `custom` |
| `width`, `height` | Viewport size, used with `custom` |
| `scale` | 1 to 4 |
| `mobile`, `touch` | Emulate a mobile or touch device |
| `format` | `png`, `jpeg`, `webp` |
| `quality` | Compression quality for lossy formats |
| `fullPage` | Capture the whole page instead of the viewport |
| `colorScheme` | `light`, `dark` |
| `delay` | Extra wait before capture, in ms |
| `timeout` | Load timeout, in s |
| `download` | Send the image as a download |

Response headers: `x-image-width`, `x-image-height`, `x-capture-ms`, `x-file-name` and,
when relevant, `x-warning`.

## Environment

| Variable | Default | Purpose |
| --- | --- | --- |
| `CHROME_PATH` | auto detected | Chrome, Edge or Chromium executable to use |
| `PORT` | `4417` | Port for `--serve` |

## Command line

| Argument | Effect |
| --- | --- |
| `--serve` | Run only the HTTP server, without a window. |
| `--stdin-lifeline` | Exit when stdin closes. Used by the macOS app to stop its backend when the app quits or crashes. |

## Files

On Windows, settings are remembered in `%LOCALAPPDATA%\web-screenshot`. The macOS app keeps
them in its preferences.

## Layout

| Folder | What it is |
| --- | --- |
| `src/` | The Rust app: capture engine, local HTTP API and (on Windows) the WebView window |
| `web/` | The Windows UI: React + [swiftcn](https://github.com/Fabian-Kleine/swiftcn) components, built into one HTML file that the binary embeds |
| `macos/` | The native macOS app in SwiftUI. It runs the Rust binary as a hidden capture backend |
| `assets/` | Icons: `icon.ico` for the executable, `icon-256.png` for the window, `icon.png` as the 1024 px source |

The macOS icon is the Icon Composer file `macos/Support/AppIcon.icon`, compiled by `actool`
into the bundle.

## Build

GitHub Actions (`.github/workflows/build.yml`) builds `web-screenshot.exe` and the zipped macOS
app on every push and pull request. Pushing a `v*` tag also publishes both on a GitHub release.

### Windows

Build the UI first (it is embedded into the executable), then the app:

```powershell
cd web; pnpm install; pnpm build; cd ..
cargo build --release
.\target\release\web-screenshot.exe
```

While working on the UI, run `web-screenshot --serve` and `pnpm dev` in `web/`: Vite proxies
`/api` to the server on port 4417.

### macOS

```sh
macos/build-app.sh          # builds web/, the Rust backend and the SwiftUI app
open "macos/build/Web Screenshot.app"
```

The app needs macOS 26 or later. It starts `web-screenshot --serve --stdin-lifeline` from inside
its bundle on a free port; the backend exits when the app quits (or crashes).

For development, run `cargo build --release` once and then `cd macos && swift run`. The app
finds the backend in `target/`, or wherever `WEB_SCREENSHOT_BACKEND` points.
