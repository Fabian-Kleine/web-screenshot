//! Native app window: a WebView pointed at the local server.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
use tokio::runtime::Runtime;
use wry::{WebContext, WebViewBuilder};

use crate::{Shared, data_dir};

enum UserEvent {
    Saved { path: Option<PathBuf>, ok: bool },
    PageLoaded,
}

/// Shows an error dialog (there is no console in release builds).
pub fn fatal(message: &str) {
    eprintln!("{message}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Web Screenshot")
        .set_description(message)
        .show();
}

pub fn run(rt: Runtime, state: Shared, url: &str) {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = match WindowBuilder::new()
        .with_title("Web Screenshot")
        .with_inner_size(LogicalSize::new(1320.0, 880.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_window_icon(Some(app_icon()))
        // Shown once the page has loaded, to avoid a white flash.
        .with_visible(false)
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(e) => return fatal(&format!("Could not create the window: {e}")),
    };

    let mut context = WebContext::new(Some(data_dir().join("webview")));
    let last_dir: Rc<RefCell<Option<PathBuf>>> = Rc::default();
    let saved_proxy = proxy.clone();
    let loaded_proxy = proxy.clone();

    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(url)
        .with_clipboard(true)
        .with_devtools(cfg!(debug_assertions))
        .with_background_color((9, 9, 11, 255))
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                let _ = loaded_proxy.send_event(UserEvent::PageLoaded);
            }
        })
        // The UI's download links end up here: ask where to save instead of
        // dropping files into Downloads silently.
        .with_download_started_handler(move |_url, path| {
            let mut dialog = rfd::FileDialog::new().set_title("Save screenshot");
            if let Some(name) = path.file_name() {
                dialog = dialog.set_file_name(name.to_string_lossy());
            }
            if let Some(ext) = path.extension() {
                let ext = ext.to_string_lossy().to_string();
                dialog = dialog.add_filter(ext.to_uppercase(), &[ext.as_str()]);
            }
            let start_dir = last_dir.borrow().clone().or_else(|| path.parent().map(PathBuf::from));
            if let Some(dir) = start_dir {
                dialog = dialog.set_directory(dir);
            }
            match dialog.save_file() {
                Some(chosen) => {
                    *last_dir.borrow_mut() = chosen.parent().map(PathBuf::from);
                    *path = chosen;
                    true
                }
                None => false,
            }
        })
        .with_download_completed_handler(move |_url, path, ok| {
            let _ = saved_proxy.send_event(UserEvent::Saved { path, ok });
        })
        .with_ipc_handler(|request| {
            if let Some(path) = request.body().strip_prefix("reveal:") {
                reveal(path);
            }
        })
        .build(&window);

    let webview = match webview {
        Ok(w) => w,
        Err(e) => {
            return fatal(&format!(
                "Could not create the web view: {e}\n\nOn Windows this needs the Microsoft Edge WebView2 Runtime."
            ));
        }
    };

    // Fallback in case the load event never fires.
    {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            let _ = proxy.send_event(UserEvent::PageLoaded);
        });
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        // Keep these alive for as long as the event loop runs.
        let _ = (&webview, &context);
        match event {
            Event::UserEvent(UserEvent::PageLoaded) => {
                if !window.is_visible() {
                    window.set_visible(true);
                    window.set_focus();
                }
            }
            Event::UserEvent(UserEvent::Saved { path, ok }) => {
                let path = path.map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let script = format!(
                    "window.__saved && window.__saved({}, {ok})",
                    serde_json::Value::String(path)
                );
                let _ = webview.evaluate_script(&script);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                window.set_visible(false);
                // Close the headless browser, otherwise it outlives the app.
                rt.block_on(async {
                    let _ = tokio::time::timeout(Duration::from_secs(5), state.pool.shutdown()).await;
                });
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn reveal(path: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{path}")).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").args(["-R", path]).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }
}

/// A simple generated icon: a dark rounded square with a camera lens.
fn app_icon() -> Icon {
    const S: u32 = 64;
    let mut rgba = vec![0u8; (S * S * 4) as usize];
    let c = (S as f32 - 1.0) / 2.0;
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32, y as f32);
            // Rounded square mask
            let r = 14.0;
            let dx = (fx - c).abs() - (c - r);
            let dy = (fy - c).abs() - (c - r);
            let outside = dx.max(0.0).hypot(dy.max(0.0)) - r;
            let square_alpha = (0.5 - outside).clamp(0.0, 1.0);
            // Lens rings
            let d = (fx - c).hypot(fy - c);
            let ring = ((4.0 - (d - 17.0).abs()).clamp(0.0, 1.0)).max((9.0 - d).clamp(0.0, 1.0));
            let (bg, fg) = (24.0, 250.0);
            let v = bg + (fg - bg) * ring;
            let i = ((y * S + x) * 4) as usize;
            rgba[i] = v as u8;
            rgba[i + 1] = v as u8;
            rgba[i + 2] = (v + 2.0).min(255.0) as u8;
            rgba[i + 3] = (square_alpha * 255.0) as u8;
        }
    }
    Icon::from_rgba(rgba, S, S).expect("valid icon")
}
