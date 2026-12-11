use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};

use chrono::Datelike;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use crate::cli::LogLevel;
use crate::events::{DAY_CHANGED_EVENT, DROP_HOVER_EVENT};
use crate::handlers::handlers;
use crate::ipc::IpcMessage;
use crate::state::AppState;
use crate::{ipc, launch, remote, window};
use burrow_core::lock::MutexExt;

const MAX_LOG_BYTES: u128 = 5 * 1024 * 1024;

/// Tells the page whether the files dragged over the window could be dropped, so the drop zone lights up.
fn drop_hover(app: &AppHandle, droppable: bool) {
    if let Err(e) = app.emit(DROP_HOVER_EVENT, droppable) {
        log::warn!("Couldn't tell the page about a drag: {e}");
    }
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

pub fn start(socket: PathBuf, initial: IpcMessage, log_level: LogLevel, hidden: bool) {
    // The log plugin would create its folder with default modes.
    if let Err(e) = burrow_core::fs::create_private_dir(&crate::log_dir()) {
        eprintln!("Cannot create the log folder: {e}");
    }
    tauri::Builder::default()
        .manage(crate::integrity::LastCheck::default())
        .manage(LastDay::default())
        .manage(crate::links::Here::default())
        .manage(crate::preview::Prepared::default())
        .plugin(log_plugin())
        .plugin(init_logging(log_level))
        .plugin(burrow_tauri::log::after_logging(|app| {
            open_profile(app);
            Ok(())
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .register_asynchronous_uri_scheme_protocol(
            crate::preview::scheme::SCHEME,
            crate::preview::scheme::handle,
        )
        .plugin(burrow_tauri::navigation::guard())
        .menu(crate::menu::build)
        .on_menu_event(crate::menu::on_event)
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. }
                if window::close_requested(window.app_handle(), window.label()) =>
            {
                api.prevent_close();
            }
            WindowEvent::DragDrop(drag) if window.label() == window::MAIN => match drag {
                tauri::DragDropEvent::Enter { paths, .. } => {
                    drop_hover(window.app_handle(), paths.iter().any(|p| is_pdf(p)));
                }
                tauri::DragDropEvent::Leave => drop_hover(window.app_handle(), false),
                tauri::DragDropEvent::Drop { paths, .. } => {
                    drop_hover(window.app_handle(), false);
                    crate::statements::commands::dropped(window.app_handle(), paths.clone());
                }
                _ => {}
            },
            // The owner may come back from changing the notifications in System Settings.
            WindowEvent::Focused(true) => {
                crate::notify::commands::refresh_later(window.app_handle())
            }
            _ => {}
        })
        .setup(move |app| {
            log::info!("Hamster {} started", env!("CARGO_PKG_VERSION"));
            crate::rates::load(&crate::config_dir());
            crate::integrity::check_in_background(app.handle().clone());
            start_reminders(app.handle().clone());
            take_initial(app.handle(), initial);
            #[cfg(debug_assertions)]
            apply_dev_frame(app);
            start_ipc(app.handle().clone(), &socket);
            // The window starts invisible (tauri.conf.json), so a hidden start never flashes it.
            if !hidden {
                window::show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(handlers())
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // Hiding the last window must not end the app; only Quit does (with an exit code).
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            RunEvent::Reopen { .. } => window::show_main(app),
            // macOS hands over a clicked link (ADR 0087); off the main thread, as a profile switch opens and
            // migrates a database.
            RunEvent::Opened { urls } => {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    for url in urls {
                        if let Err(e) = crate::links::open(&app, url.as_str()) {
                            launch::queue(
                                &app,
                                IpcMessage::Error {
                                    message: e.to_string(),
                                },
                            );
                        }
                    }
                });
            }
            _ => {}
        });
}

/// A launch for the page waits for it; a request that started the app (`hamster show`) runs now, and its
/// failure shows in the window, as no terminal waits for the answer.
fn take_initial(app: &AppHandle, initial: IpcMessage) {
    if matches!(
        initial,
        IpcMessage::Activate { .. } | IpcMessage::Error { .. } | IpcMessage::Show { .. }
    ) {
        app.state::<AppState>().launches.push(initial);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = remote::handle(app.clone(), initial).await {
            launch::queue(&app, IpcMessage::Error { message: e.message });
        }
    });
}

fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_log::Builder::new()
        .targets([
            Target::new(TargetKind::Stdout),
            Target::new(TargetKind::LogDir { file_name: None }),
        ])
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .max_file_size(MAX_LOG_BYTES)
        .timezone_strategy(TimezoneStrategy::UseLocal)
        // The dispatch caps every later `log::set_max_level`, so it lets everything through; `init_logging`
        // sets the effective level.
        .level(log::LevelFilter::Trace)
        .level_for("tao", log::LevelFilter::Warn)
        .level_for("wry", log::LevelFilter::Warn)
        .level_for("tauri_runtime_wry", log::LevelFilter::Info)
        .build()
}

/// Runs after `log_plugin`'s setup, which raises the max level to `Trace`, and applies the effective level.
fn init_logging(level: LogLevel) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("log-level")
        .setup(move |_, _| {
            log::set_max_level(level.into());
            Ok(())
        })
        .build()
}

/// Opens the profile once the log plugins are set up, so what it logs while opening reaches the log.
fn open_profile(app: &AppHandle) {
    let config_dir = crate::config_dir();
    let active = crate::profiles::open(&config_dir, &crate::profiles::default_name())
        .unwrap_or_else(|e| crate::fail(&format!("Hamster can't open its profile: {e}")));
    let state = AppState::open(&config_dir, &active.dir)
        .unwrap_or_else(|e| crate::fail(&format!("Hamster can't open its data: {e}")));
    let notices = crate::profiles::switch::prepare(&config_dir, &state.db());
    state.notices.lock_unpoisoned().extend(notices);
    app.manage(state);
}

/// How long a failed or empty fetch of the ECB rates waits before the next try.
const RATES_RETRY: std::time::Duration = std::time::Duration::from_secs(3 * 60 * 60);

/// Fetches the ECB rates the app lacks: at start, then while today's are missing, at most every three hours
/// (ADR 0117).
fn refresh_rates(app: &AppHandle, last_try: &mut Option<std::time::SystemTime>) {
    let today = chrono::Local::now().date_naive();
    if crate::rates::current().newest() >= Some(today)
        || last_try.is_some_and(|t| t.elapsed().is_ok_and(|waited| waited < RATES_RETRY))
    {
        return;
    }
    *last_try = Some(std::time::SystemTime::now());
    match crate::rates::refresh(&crate::config_dir()) {
        Ok(0) => {}
        Ok(added) => {
            log::info!("Fetched {added} ECB rates");
            if let Err(e) = app.emit(crate::events::RATES_CHANGED, ()) {
                log::warn!("Couldn't tell the page about the new rates: {e}");
            }
        }
        Err(e) => log::info!("Couldn't fetch the ECB rates: {e}"),
    }
}

/// How often the running app looks for due reminders.
const REMINDER_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30 * 60);

/// How often `sleep_by_wall_clock` compares the clock, so a wake catches up within it.
const CLOCK_TICK: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// Durations measured across the Mac's sleep (`Instant`, `thread::sleep`) stand still, so these use the wall clock.
fn sleep_by_wall_clock(duration: std::time::Duration) {
    let until = std::time::SystemTime::now() + duration;
    while std::time::SystemTime::now() < until {
        std::thread::sleep(CLOCK_TICK);
    }
}

/// Reads the notification permission and tells due reminders, now and every half hour while the app runs
/// (ADR 0092, ADR 0093).
fn start_reminders(app: AppHandle) {
    std::thread::spawn(move || {
        let mut rates_tried = None;
        loop {
            check_day(&app);
            crate::notify::commands::refresh(&app);
            let state = app.state::<AppState>();
            let db = state.db();
            let told = crate::reminders::tell(
                &db,
                db.dir(),
                &state.settings.get(),
                chrono::Local::now().naive_local(),
                crate::date::DateOrder::system(),
                |notification| state.notifier.deliver(&app, notification),
            );
            match told {
                Ok(0) => {}
                Ok(n) => log::info!("Told {n} reminders"),
                Err(e) => log::warn!("Couldn't tell the reminders: {:?}", e.kind()),
            }
            refresh_rates(&app, &mut rates_tried);
            sleep_by_wall_clock(REMINDER_INTERVAL);
        }
    });
}

/// The local date the app last saw, as days since the Common Era.
struct LastDay(AtomicI32);

impl Default for LastDay {
    fn default() -> Self {
        Self(AtomicI32::new(today()))
    }
}

fn today() -> i32 {
    chrono::Local::now().date_naive().num_days_from_ce()
}

/// On a new local day starts the tax year the calendar reached and tells the page to read every view
/// that counts days again; the app may have run, or slept, through midnight.
pub fn check_day(app: &AppHandle) {
    let today = today();
    let Some(last) = app.try_state::<LastDay>() else {
        return;
    };
    if last.0.swap(today, Ordering::Relaxed) == today {
        return;
    }
    log::info!("A new day began");
    match crate::taxyears::start_on_launch(&app.state::<AppState>().db(), chrono::Local::now()) {
        Ok(written) => written
            .iter()
            .for_each(|w| crate::db::commands::announce(app, w)),
        Err(e) => log::warn!("Couldn't start the tax years: {:?}", e.kind()),
    }
    if let Err(e) = app.emit(DAY_CHANGED_EVENT, ()) {
        log::warn!("Couldn't tell the page the day changed: {e}");
    }
}

#[cfg(debug_assertions)]
fn apply_dev_frame(app: &tauri::App) {
    let Some(window) = app.get_webview_window(window::MAIN) else {
        return;
    };
    crate::dev::keep_painting_when_covered(&window);
    let Some((x, y, w, h)) = crate::dev::window_frame() else {
        return;
    };
    let _ = window.set_position(tauri::LogicalPosition::new(x, y));
    let _ = window.set_size(tauri::LogicalSize::new(w, h));
}

/// Without the socket the app still runs, only without single-instance handoff.
fn start_ipc(handle: AppHandle, socket: &Path) {
    let listener = match ipc::bind(socket) {
        Ok(listener) => listener,
        Err(e) => {
            log::warn!("Cannot listen on the socket: {:?}", e.kind());
            return;
        }
    };
    tauri::async_runtime::spawn(ipc::serve(listener, move |message| {
        remote::handle(handle.clone(), message)
    }));
}
