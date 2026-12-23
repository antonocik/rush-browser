//! The desktop window: the same UI, hosted in the platform webview instead of the system
//! browser (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux).
//!
//! One process owns the engine and every window. Launching Rush again asks the running
//! instance for another window (see `POST /api/window`), exactly like Chrome does, so two
//! windows never fight over the same data files.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder, WindowId};
use wry::{WebView, WebViewBuilder};

const APP: &str = "Rush";

enum UiEvent {
    Title(u64, String),
    Open(Option<String>),
}

/// Shows the first window, then any window another launch asks for. `url` is the local server
/// this window is served from.
///
/// Never returns `Ok`: the event loop ends the process once the last window is closed, so a
/// `Result` is only ever `Err`, carrying why no window could be shown.
pub fn run(
    url: String,
    initial: Option<String>,
    requests: Receiver<Option<String>>,
) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    {
        let proxy = proxy.clone();
        std::thread::Builder::new()
            .name("rush-windows".into())
            .spawn(move || {
                for target in requests {
                    if proxy.send_event(UiEvent::Open(target)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| format!("kanal jendela gagal dibuat: {e}"))?;
    }

    let mut shell = Shell::default();
    shell.open(&event_loop, &url, initial.as_deref(), &proxy)?;

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UiEvent::Title(key, label)) => shell.retitle(key, &label),
            Event::UserEvent(UiEvent::Open(requested)) => {
                if let Err(e) = shell.open(target, &url, requested.as_deref(), &proxy) {
                    tracing::error!("{e}");
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                shell.close(window_id);
                // The engine lives as long as a window needs it, then the process goes away.
                if shell.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    });
}

#[derive(Default)]
struct Shell {
    windows: HashMap<WindowId, (Window, WebView)>,
    by_key: HashMap<u64, WindowId>,
    next_key: u64,
}

impl Shell {
    fn open(
        &mut self,
        target: &EventLoopWindowTarget<UiEvent>,
        url: &str,
        requested: Option<&str>,
        proxy: &EventLoopProxy<UiEvent>,
    ) -> Result<(), String> {
        let window = WindowBuilder::new()
            .with_title(APP)
            .with_inner_size(LogicalSize::new(1280.0, 860.0))
            .with_min_inner_size(LogicalSize::new(420.0, 320.0))
            .build(target)
            .map_err(|e| format!("jendela tidak bisa dibuka: {e}"))?;

        let key = self.next_key;
        self.next_key += 1;

        let proxy = proxy.clone();
        let webview = WebViewBuilder::new()
            .with_url(&crate::open_url(url, requested))
            // Tab titles live in the document; mirror them into the title bar like a browser.
            .with_document_title_changed_handler(move |title| {
                let title = title.trim();
                let label = if title.is_empty() { APP } else { title };
                let _ = proxy.send_event(UiEvent::Title(key, label.to_string()));
            })
            .build(&window)
            .map_err(|e| format!("webview tidak bisa dibuat: {e}"))?;

        self.by_key.insert(key, window.id());
        self.windows.insert(window.id(), (window, webview));
        Ok(())
    }

    fn retitle(&self, key: u64, label: &str) {
        if let Some((window, _)) = self.by_key.get(&key).and_then(|id| self.windows.get(id)) {
            window.set_title(label);
        }
    }

    fn close(&mut self, id: WindowId) {
        self.windows.remove(&id);
        self.by_key.retain(|_, window_id| *window_id != id);
    }

    fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}
