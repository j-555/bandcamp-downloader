#![windows_subsystem = "windows"]

mod art;
mod card;
mod error;
mod field;
mod lifetime;
mod meter;
mod panels;
mod process;
mod queue;
mod row;
mod service_menu;
mod services;
mod settings;
mod state;
mod tasks;
mod theme;
mod thumbs;
mod ui;

use gpui::{prelude::*, *};
use settings::Settings;
use state::Queue;

#[derive(Default, PartialEq, Copy, Clone)]
enum Page {
    #[default]
    Save,
    Queue,
    Settings,
}

struct Desktop {
    services_open: bool,
    detected: Option<services::Kind>,
    removing: bool,
    thumbs: thumbs::Cache,
    preview_url: String,
    focus: FocusHandle,
    page: Page,
    options: Settings,
    draft: field::Field,
    filename: field::Field,
    discography: bool,
    release: Option<art::Release>,
    loading: bool,
    pending: Option<String>,
    queue: Queue,
    active: Option<process::Active>,
    message: String,
    ready: bool,
    saving: bool,
    dirty: bool,
}
impl Desktop {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        initial: error::Result<Settings>,
        ready: bool,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let (options, message) = match initial {
            Ok(s) => (s, String::new()),
            Err(e) => (Settings::default(), e.to_string()),
        };
        let filename = field::Field::new(options.template.clone());
        Self {
            services_open: false,
            detected: None,
            thumbs: Default::default(),
            removing: false,
            preview_url: String::new(),
            focus,
            page: Page::Save,
            options,
            draft: Default::default(),
            filename,
            discography: false,
            release: None,
            loading: false,
            pending: None,
            queue: Queue::default(),
            active: None,
            message,
            ready,
            saving: false,
            dirty: false,
        }
    }
}

fn main() {
    let job = lifetime::supervise();
    let ready = job.is_ok();
    let initial = job
        .map_err(error::Error::from)
        .and_then(|_| Settings::load(&settings::file()?));
    gpui_platform::application()
        .with_assets(theme::Assets)
        .run(move |cx| {
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(1100.), px(800.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(630.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("bandcamp downloader".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let opened = cx.open_window(options, move |window, cx| {
                cx.new(|cx| Desktop::new(window, cx, initial, ready))
            });
            opened.detach_and_log_err(cx);
            cx.activate(true);
        });
}
