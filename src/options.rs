//! Request option parsing and validation.

use serde_json::{Map, Value};

pub struct DevicePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub is_mobile: bool,
    pub has_touch: bool,
    pub user_agent: Option<&'static str>,
}

const IPHONE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const ANDROID_UA: &str = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const IPAD_UA: &str = "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

pub const DEVICE_PRESETS: &[DevicePreset] = &[
    DevicePreset { id: "desktop", label: "Desktop", width: 1440, height: 900, scale: 2.0, is_mobile: false, has_touch: false, user_agent: None },
    DevicePreset { id: "desktop-hd", label: "Desktop HD", width: 1920, height: 1080, scale: 2.0, is_mobile: false, has_touch: false, user_agent: None },
    DevicePreset { id: "laptop", label: "Laptop", width: 1280, height: 800, scale: 2.0, is_mobile: false, has_touch: false, user_agent: None },
    DevicePreset { id: "tablet", label: "Tablet", width: 820, height: 1180, scale: 2.0, is_mobile: true, has_touch: true, user_agent: Some(IPAD_UA) },
    DevicePreset { id: "mobile", label: "iPhone", width: 393, height: 852, scale: 3.0, is_mobile: true, has_touch: true, user_agent: Some(IPHONE_UA) },
    DevicePreset { id: "android", label: "Android", width: 412, height: 915, scale: 3.0, is_mobile: true, has_touch: true, user_agent: Some(ANDROID_UA) },
];

pub const MIN_VIEWPORT: f64 = 200.0;
pub const MAX_VIEWPORT: f64 = 3840.0;
pub const MIN_SCALE: f64 = 1.0;
pub const MAX_SCALE: f64 = 4.0;
pub const MAX_DELAY_MS: f64 = 60_000.0;
pub const MAX_TIMEOUT_S: f64 = 600.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
}

impl ImageFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }
    /// Largest output height (device pixels) the encoder can produce.
    pub fn max_height(self) -> u32 {
        match self {
            Self::Webp => 16_383,
            Self::Jpeg | Self::Png => 65_535,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScreenshotOptions {
    pub url: String,
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub is_mobile: bool,
    pub has_touch: bool,
    pub user_agent: Option<String>,
    pub format: ImageFormat,
    pub quality: u8,
    pub full_page: bool,
    pub dark: bool,
    pub delay_ms: u64,
    pub timeout_s: u64,
}

pub struct OptionsError(pub String);

fn err<T>(msg: impl Into<String>) -> Result<T, OptionsError> {
    Err(OptionsError(msg.into()))
}

fn is_empty(v: &Value) -> bool {
    matches!(v, Value::Null) || matches!(v, Value::String(s) if s.is_empty())
}

fn num(input: &Map<String, Value>, name: &str) -> Result<Option<f64>, OptionsError> {
    let Some(v) = input.get(name).filter(|v| !is_empty(v)) else {
        return Ok(None);
    };
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    };
    match n {
        Some(n) if n.is_finite() => Ok(Some(n)),
        _ => err(format!("\"{name}\" must be a number")),
    }
}

fn boolean(input: &Map<String, Value>, name: &str) -> Option<bool> {
    let v = input.get(name).filter(|v| !is_empty(v))?;
    Some(match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => matches!(s.to_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        _ => false,
    })
}

fn string(input: &Map<String, Value>, name: &str, fallback: &str) -> String {
    match input.get(name) {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => fallback.to_string(),
    }
}

fn normalize_url(raw: Option<&Value>) -> Result<String, OptionsError> {
    let Some(Value::String(raw)) = raw else {
        return err("\"url\" is required");
    };
    let mut value = raw.trim().to_string();
    if value.is_empty() {
        return err("\"url\" is required");
    }
    let has_scheme = value
        .split_once("://")
        .is_some_and(|(s, _)| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)));
    if !has_scheme {
        // Local dev servers are usually plain http.
        let lower = value.to_lowercase();
        let local = lower.starts_with("localhost") || lower.starts_with("127.") || lower.starts_with("[::1]");
        value = format!("{}://{value}", if local { "http" } else { "https" });
    }
    let lower = value.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return err("Only http and https URLs are supported");
    }
    if value.contains(char::is_whitespace) {
        return err("\"url\" is not a valid URL");
    }
    Ok(value)
}

pub fn parse(input: &Map<String, Value>) -> Result<ScreenshotOptions, OptionsError> {
    let url = normalize_url(input.get("url"))?;

    let device = string(input, "device", "desktop").to_lowercase();
    let preset = if device == "custom" {
        &DEVICE_PRESETS[0]
    } else {
        match DEVICE_PRESETS.iter().find(|p| p.id == device) {
            Some(p) => p,
            None => {
                let names: Vec<_> = DEVICE_PRESETS.iter().map(|p| p.id).chain(["custom"]).collect();
                return err(format!("\"device\" must be one of: {}", names.join(", ")));
            }
        }
    };

    let width = num(input, "width")?.unwrap_or(preset.width as f64).clamp(MIN_VIEWPORT, MAX_VIEWPORT).round() as u32;
    let height = num(input, "height")?.unwrap_or(preset.height as f64).clamp(MIN_VIEWPORT, MAX_VIEWPORT).round() as u32;
    let scale = num(input, "scale")?.unwrap_or(preset.scale).clamp(MIN_SCALE, MAX_SCALE);

    let format = match string(input, "format", "png").to_lowercase().as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::Webp,
        _ => return err("\"format\" must be one of: png, jpeg, webp"),
    };
    let quality = num(input, "quality")?.unwrap_or(90.0).clamp(1.0, 100.0).round() as u8;

    let dark = match string(input, "colorScheme", "light").to_lowercase().as_str() {
        "light" => false,
        "dark" => true,
        _ => return err("\"colorScheme\" must be \"light\" or \"dark\""),
    };

    let delay_ms = num(input, "delay")?.unwrap_or(0.0).clamp(0.0, MAX_DELAY_MS).round() as u64;
    let timeout_s = num(input, "timeout")?.unwrap_or(90.0).clamp(5.0, MAX_TIMEOUT_S).round() as u64;

    Ok(ScreenshotOptions {
        url,
        device,
        width,
        height,
        scale,
        is_mobile: boolean(input, "mobile").unwrap_or(preset.is_mobile),
        has_touch: boolean(input, "touch").unwrap_or(preset.has_touch),
        user_agent: preset.user_agent.map(str::to_string),
        format,
        quality,
        full_page: boolean(input, "fullPage").unwrap_or(false),
        dark,
        delay_ms,
        timeout_s,
    })
}
