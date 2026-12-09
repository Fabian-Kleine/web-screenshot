//! Headless Chrome / Edge capture over the DevTools protocol.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use base64::Engine;
use chromiumoxide::cdp::browser_protocol::emulation::{
    MediaFeature, SetDeviceMetricsOverrideParams, SetTouchEmulationEnabledParams,
};
use chromiumoxide::cdp::browser_protocol::network::SetUserAgentOverrideParams;
use chromiumoxide::cdp::browser_protocol::page::{
    CaptureScreenshotFormat, CaptureScreenshotParams, NavigateParams, Viewport,
};
use chromiumoxide::cdp::browser_protocol::target::{CreateBrowserContextParams, CreateTargetParams};
use chromiumoxide::cdp::js_protocol::runtime::EvaluateParams;
use chromiumoxide::{Browser, BrowserConfig, Page};
use futures::StreamExt;
use image::{ImageEncoder, RgbaImage};
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;

use crate::options::{ImageFormat, ScreenshotOptions};

/// Chrome cannot reliably capture a single image taller than this
/// (device pixels). Taller full page captures are stitched from tiles.
const SINGLE_CAPTURE_MAX: u32 = 16_384;
const TILE_DEVICE_PX: f64 = 8_192.0;

pub struct CaptureResult {
    pub image: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub tiles: u32,
    pub load_timed_out: bool,
    pub truncated: bool,
}

struct Running {
    browser: Arc<Browser>,
    alive: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct BrowserPool {
    inner: Mutex<Option<Running>>,
}

impl BrowserPool {
    /// Returns the shared browser, launching (or relaunching) it if needed.
    pub async fn get(&self) -> Result<Arc<Browser>> {
        let mut guard = self.inner.lock().await;
        if let Some(r) = guard.as_ref() {
            if r.alive.load(Ordering::SeqCst) {
                return Ok(r.browser.clone());
            }
        }
        let running = launch().await?;
        let browser = running.browser.clone();
        *guard = Some(running);
        Ok(browser)
    }

    /// Closes the headless browser. Child processes are not cleaned up
    /// automatically when the app exits, so this must run before exiting.
    pub async fn shutdown(&self) {
        let Some(running) = self.inner.lock().await.take() else { return };
        match Arc::try_unwrap(running.browser) {
            Ok(mut browser) => {
                let _ = browser.close().await;
                let _ = browser.wait().await;
            }
            // A capture still holds a reference; dropping the last one kills
            // the process (kill_on_drop), and so does process exit below.
            Err(browser) => drop(browser),
        }
        let _ = tokio::fs::remove_dir_all(browser_profile_dir()).await;
    }
}

async fn launch() -> Result<Running> {
    let mut builder = BrowserConfig::builder()
        .new_headless_mode()
        .viewport(None)
        .request_timeout(Duration::from_secs(MAX_REQUEST_SECS))
        .launch_timeout(Duration::from_secs(30))
        .args(["--hide-scrollbars", "--mute-audio", "--disable-dev-shm-usage"])
        // Own profile per app run: the library default is shared by every
        // chromiumoxide program on the machine, and Chromium refuses to start
        // on a profile that another instance holds.
        .user_data_dir(browser_profile_dir());
    if let Ok(path) = std::env::var("CHROME_PATH") {
        builder = builder.chrome_executable(path);
    }
    let config = builder.build().map_err(|e| {
        anyhow!("{e}. Install Google Chrome or Microsoft Edge, or set CHROME_PATH to a Chromium based browser.")
    })?;
    let (browser, mut handler) = Browser::launch(config).await.context("Failed to launch the browser")?;

    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();
    tokio::spawn(async move {
        // Individual event errors are not fatal; the stream only ends when
        // the browser connection is gone.
        while handler.next().await.is_some() {}
        flag.store(false, Ordering::SeqCst);
    });
    Ok(Running { browser: Arc::new(browser), alive })
}

const MAX_REQUEST_SECS: u64 = 600;

pub fn browser_profile_dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("web-screenshot-{}", std::process::id()))
}

async fn eval<T: DeserializeOwned>(page: &Page, expression: &str) -> Result<T> {
    let params = EvaluateParams::builder()
        .expression(expression)
        .await_promise(true)
        .return_by_value(true)
        .build()
        .map_err(|e| anyhow!(e))?;
    let res = page.evaluate_expression(params).await?;
    Ok(res.into_value()?)
}

const WAIT_FOR_NETWORK_IDLE: &str = r#"(async () => {
  const deadline = Date.now() + 10000;
  let last = -1, stableSince = Date.now();
  while (Date.now() < deadline) {
    const n = performance.getEntriesByType('resource').length;
    if (n !== last) { last = n; stableSince = Date.now(); }
    else if (document.readyState === 'complete' && Date.now() - stableSince >= 700) break;
    await new Promise(r => setTimeout(r, 100));
  }
  return true;
})()"#;

fn scroll_through_page(max_css: u32) -> String {
    // Makes lazy loaded images and scroll triggered content appear.
    format!(
        r#"(async () => {{
  const step = Math.max(200, Math.floor(window.innerHeight * 0.8));
  const max = Math.min(document.documentElement.scrollHeight, {max_css});
  for (let y = 0; y < max; y += step) {{
    window.scrollTo(0, y);
    await new Promise(r => setTimeout(r, 120));
  }}
  window.scrollTo(0, 0);
  await new Promise(r => setTimeout(r, 400));
  return true;
}})()"#
    )
}

const PAGE_HEIGHT: &str = "Math.max(document.body ? document.body.scrollHeight : 0, document.documentElement.scrollHeight)";
const FONTS_READY: &str = "(async () => { if (document.fonts) await document.fonts.ready; return true; })()";

pub async fn capture(pool: &BrowserPool, opts: &ScreenshotOptions) -> Result<CaptureResult> {
    let browser = pool.get().await?;
    // Fresh, isolated context per capture: no shared cookies or storage.
    let context_id = browser.create_browser_context(CreateBrowserContextParams::default()).await?;
    let target = CreateTargetParams::builder()
        .url("about:blank")
        .browser_context_id(context_id.clone())
        .build()
        .map_err(|e| anyhow!(e))?;

    let result = async {
        let page = browser.new_page(target).await?;
        let res = capture_page(&page, opts).await;
        let _ = page.close().await;
        res
    }
    .await;
    let _ = browser.dispose_browser_context(context_id).await;
    result
}

async fn capture_page(page: &Page, opts: &ScreenshotOptions) -> Result<CaptureResult> {
    page.execute(
        SetDeviceMetricsOverrideParams::builder()
            .width(opts.width as i64)
            .height(opts.height as i64)
            .device_scale_factor(opts.scale)
            .mobile(opts.is_mobile)
            .build()
            .map_err(|e| anyhow!(e))?,
    )
    .await?;
    if opts.has_touch {
        page.execute(SetTouchEmulationEnabledParams::new(true)).await?;
    }
    if let Some(ua) = &opts.user_agent {
        page.execute(SetUserAgentOverrideParams::new(ua.clone())).await?;
    }
    page.emulate_media_features(vec![
        MediaFeature::new("prefers-color-scheme", if opts.dark { "dark" } else { "light" }),
        MediaFeature::new("prefers-reduced-motion", "reduce"),
    ])
    .await?;

    let navigate = NavigateParams::builder().url(&opts.url).build().map_err(|e| anyhow!(e))?;
    let timeout = Duration::from_secs(opts.timeout_s);
    let started = Instant::now();
    let load_timed_out = match tokio::time::timeout(timeout, page.goto(navigate)).await {
        Ok(Ok(_)) => false,
        Ok(Err(e)) => {
            let msg = e.to_string();
            // Slow pages can make the CDP request itself time out; capture
            // whatever has rendered instead of failing.
            if msg.to_lowercase().contains("timeout") { true } else { return Err(anyhow!("Could not load the page ({msg})")) }
        }
        Err(_) => true,
    };

    let remaining = timeout.saturating_sub(started.elapsed()).max(Duration::from_secs(3));
    let _ = tokio::time::timeout(remaining, eval::<bool>(page, WAIT_FOR_NETWORK_IDLE)).await;

    let max_css_height = (opts.format.max_height() as f64 / opts.scale).floor() as u32;
    if opts.full_page {
        let _ = tokio::time::timeout(Duration::from_secs(120), eval::<bool>(page, &scroll_through_page(max_css_height))).await;
        let _ = tokio::time::timeout(Duration::from_secs(5), eval::<bool>(page, WAIT_FOR_NETWORK_IDLE)).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(10), eval::<bool>(page, FONTS_READY)).await;
    if opts.delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(opts.delay_ms)).await;
    }

    let mut css_height = opts.height;
    let mut truncated = false;
    if opts.full_page {
        let page_height = eval::<f64>(page, PAGE_HEIGHT).await.unwrap_or(opts.height as f64).ceil() as u32;
        truncated = page_height > max_css_height;
        css_height = page_height.min(max_css_height).max(opts.height);
    }

    let width_px = (opts.width as f64 * opts.scale).round() as u32;
    let height_px = (css_height as f64 * opts.scale).round() as u32;

    if height_px <= SINGLE_CAPTURE_MAX {
        let image = screenshot(page, opts, 0.0, css_height as f64, opts.format).await?;
        return Ok(CaptureResult { image, width: width_px, height: height_px, tiles: 1, load_timed_out, truncated });
    }

    // Stitch tall pages from PNG tiles, then encode once.
    let mut canvas = RgbaImage::new(width_px, height_px);
    let mut tiles = 0;
    let mut dev_y = 0.0_f64;
    while (dev_y as u32) < height_px {
        let dev_h = TILE_DEVICE_PX.min(height_px as f64 - dev_y);
        let png = screenshot(page, opts, dev_y / opts.scale, dev_h / opts.scale, ImageFormat::Png).await?;
        let tile = image::load_from_memory_with_format(&png, image::ImageFormat::Png)?.to_rgba8();
        let paste_h = tile.height().min(height_px - dev_y as u32);
        let paste_w = tile.width().min(width_px);
        let view = image::imageops::crop_imm(&tile, 0, 0, paste_w, paste_h).to_image();
        image::imageops::replace(&mut canvas, &view, 0, dev_y as i64);
        dev_y += dev_h;
        tiles += 1;
    }
    let (format, quality) = (opts.format, opts.quality);
    let image = tokio::task::spawn_blocking(move || encode(canvas, format, quality)).await??;
    Ok(CaptureResult { image, width: width_px, height: height_px, tiles, load_timed_out, truncated })
}

async fn screenshot(page: &Page, opts: &ScreenshotOptions, y: f64, height: f64, format: ImageFormat) -> Result<Vec<u8>> {
    let mut builder = CaptureScreenshotParams::builder()
        .format(match format {
            ImageFormat::Png => CaptureScreenshotFormat::Png,
            ImageFormat::Jpeg => CaptureScreenshotFormat::Jpeg,
            ImageFormat::Webp => CaptureScreenshotFormat::Webp,
        })
        .clip(Viewport { x: 0.0, y, width: opts.width as f64, height, scale: 1.0 })
        .capture_beyond_viewport(opts.full_page)
        .from_surface(true);
    if format != ImageFormat::Png {
        builder = builder.quality(opts.quality as i64);
    }
    let res = page.execute(builder.build()).await.context("Screenshot failed")?;
    let data: &str = res.result.data.as_ref();
    Ok(base64::engine::general_purpose::STANDARD.decode(data)?)
}

fn encode(canvas: RgbaImage, format: ImageFormat, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let (w, h) = canvas.dimensions();
    match format {
        ImageFormat::Png => {
            image::codecs::png::PngEncoder::new_with_quality(
                &mut out,
                image::codecs::png::CompressionType::Fast,
                image::codecs::png::FilterType::Adaptive,
            )
            .write_image(canvas.as_raw(), w, h, image::ExtendedColorType::Rgba8)?;
        }
        ImageFormat::Jpeg => {
            let rgb = image::DynamicImage::ImageRgba8(canvas).to_rgb8();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                .write_image(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)?;
        }
        ImageFormat::Webp => {
            image::codecs::webp::WebPEncoder::new_lossless(&mut out)
                .write_image(canvas.as_raw(), w, h, image::ExtendedColorType::Rgba8)?;
        }
    }
    Ok(out)
}
