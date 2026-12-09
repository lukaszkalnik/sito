//! Thin Tauri layer: exposes `sito-core` to the UI as commands and events.

mod accept;
mod analysis;
mod cache_settings;
mod drive;
mod error;
mod focus;
mod language;
mod menu;
mod missing;
mod navigation;
mod protocol;
mod reject;
mod scan;
mod series;
mod smoke;
mod throttle;
mod thumbnails;
mod undo;
mod update;
mod viewer;
mod window_fit;

use tauri::Manager;

/// Builds and runs the Tauri application.
///
/// # Errors
///
/// Returns an error if the application fails to start.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    with_commands(with_protocols(with_e2e_driver(tauri::Builder::default())))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(navigation::init())
        // Tracks and saves the size and position of both windows across launches.
        // The windows are placed by `window_fit::show_placed` from the saved state
        // instead of the plugin, whose own restore runs later on the main thread and
        // would move a shown window.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window_fit::STATE_FLAGS)
                .skip_initial_state("main")
                .skip_initial_state(viewer::LABEL)
                .build(),
        )
        .on_window_event(|window, event| {
            window_fit::save_on_close(window, event);
            viewer::on_window_event(window, event);
        })
        .on_menu_event(|app, event| menu::on_menu_event(app, &event))
        .manage(scan::state::AppState::default())
        .manage(viewer::ViewerState::default())
        .manage(update::UpdateState::default())
        .manage(missing::Reported::default())
        .manage(cache_settings::gate::CacheGate::default())
        .manage(analysis::AnalysisState::default())
        .setup(|app| setup(app))
        .run(tauri::generate_context!())
}

/// Registers the commands the windows call.
fn with_commands(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.invoke_handler(tauri::generate_handler![
        scan::start_scan,
        scan::get_timeline,
        scan::refresh::refresh_folder,
        missing::check_photo_file,
        series::get_series,
        series::edit::edit_series,
        viewer::open_viewer,
        viewer::current_viewer_request,
        viewer::page::get_viewer_photo,
        reject::reject_photo,
        undo::undo,
        undo::get_undo_state,
        accept::accept_photo,
        accept::unaccept_photo,
        accept::get_accepted_ids,
        analysis::prioritize_analysis,
        focus::get_focus_marks,
        update::check_for_update,
        update::install_update,
        update::open_release_page,
        language::get_language,
        language::set_language,
        cache_settings::get_cache_settings,
        cache_settings::measure_cache,
        cache_settings::set_thumbnail_limit,
        cache_settings::clear_thumbnails,
        cache_settings::clear_photo_data,
        cache_settings::reveal_cache_folder,
        cache_settings::relocation::check_cache_folder,
        cache_settings::relocation::move_cache,
        cache_settings::relocation::cancel_cache_move
    ])
}

/// Registers the `thumb:` and `photo:` protocols that serve images to the
/// windows.
fn with_protocols(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        .register_asynchronous_uri_scheme_protocol(thumbnails::SCHEME, |ctx, request, responder| {
            thumbnails::handle(&ctx, &request, responder);
        })
        .register_asynchronous_uri_scheme_protocol(
            viewer::photo_protocol::SCHEME,
            |ctx, request, responder| {
                viewer::photo_protocol::handle(&ctx, &request, responder);
            },
        )
}

/// Adds the embedded `WebDriver` server of the end-to-end tests (feature `e2e`,
/// never in a shipped build). It listens on `127.0.0.1`, on the port in
/// `TAURI_WEBDRIVER_PORT` (default 4445).
#[cfg(feature = "e2e")]
fn with_e2e_driver(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.plugin(tauri_plugin_wdio_webdriver::init())
}

/// Without the feature `e2e`, the builder as it is.
#[cfg(not(feature = "e2e"))]
fn with_e2e_driver(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

/// Registers the logger, opens the action log and the caches (where the
/// settings in the log put them), loads the language, starts the analysis
/// pass, and shows the main window with its menu.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    if cfg!(debug_assertions) {
        app.handle().plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                .build(),
        )?;
    }
    let log = open_action_log(app.handle());
    let cache = cache_settings::CacheSettings::load(log.as_ref(), app_cache_dir(app.handle()));
    let cache_dir = cache.dir();
    app.manage(thumbnails::Thumbnails::new(
        sito_core::cache_dir::thumbnails_dir(&cache_dir),
    )?);
    if let Err(err) = std::fs::create_dir_all(&cache_dir) {
        log::warn!("cannot create {}: {err}", cache_dir.display());
    }
    app.manage(scan::photo_cache::PhotoCacheState::open(
        &sito_core::cache_dir::photo_cache_file(&cache_dir),
    ));
    app.manage(cache);
    app.manage(language::LanguageState::load(log.as_ref()));
    app.manage(reject::Actions::new(log));
    analysis::start(app.handle().clone());
    // The main window is created hidden from the config.
    if let Some(main) = app.get_webview_window("main") {
        // Without the menu the app still works; only the licenses are out of reach.
        if let Err(err) = menu::install_menu(app.handle(), &main) {
            log::warn!("cannot create the menu: {err}");
        }
        window_fit::show_placed(&main);
    }
    if smoke::enabled(std::env::var_os(smoke::ENV).as_deref()) {
        smoke::spawn(app.handle().clone());
    }
    Ok(())
}

/// The app cache folder, or a `sito` folder in the temp folder (with a
/// warning) if the system has none.
fn app_cache_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    app.path().app_cache_dir().unwrap_or_else(|err| {
        log::warn!("no app cache folder ({err}); using the temp folder");
        std::env::temp_dir().join("sito")
    })
}

/// Opens the log of file operations in the app data folder, or `None` (with a
/// warning) if that fails; rejecting photos is then refused.
fn open_action_log(app: &tauri::AppHandle) -> Option<sito_core::actions::ActionLog> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| log::warn!("no app data folder: {err}"))
        .ok()?;
    std::fs::create_dir_all(&dir)
        .map_err(|err| log::warn!("cannot create {}: {err}", dir.display()))
        .ok()?;
    sito_core::actions::ActionLog::open(&dir.join("sito.db"))
        .map_err(|err| log::warn!("cannot open the action log: {err}"))
        .ok()
}
