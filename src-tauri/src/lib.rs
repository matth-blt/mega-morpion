//! Méga Morpion: Tauri entry point and commands.

pub mod app;
pub mod code;
pub mod game;
pub mod net;
pub mod session;

use tauri::{AppHandle, Emitter, Manager, State, Theme, WebviewWindow};

use app::{App, Found, HostInfo, Problem, Ui};
use session::View;

struct TauriUi(AppHandle);

impl Ui for TauriUi {
    fn view(&self, view: &View) {
        let _ = self.0.emit("view", view);
    }

    fn peer_joined(&self) {
        let _ = self.0.emit("peer_joined", ());
    }

    fn peer_left(&self, reason: Problem) {
        let _ = self.0.emit("peer_left", reason);
    }

    fn host_stopped(&self, reason: Problem) {
        let _ = self.0.emit("host_stopped", reason);
    }
}

type Shared<'a> = State<'a, App<TauriUi>>;

#[tauri::command]
fn start_local(app: Shared<'_>) -> View {
    app.start_local()
}

#[tauri::command]
async fn host_game(app: Shared<'_>) -> Result<HostInfo, Problem> {
    app.host_game().await
}

#[tauri::command]
async fn find_host(app: Shared<'_>, code: String) -> Result<Found, Problem> {
    app.find_host(&code).await
}

#[tauri::command]
async fn join_game(app: Shared<'_>, code: String, ip: String) -> Result<(), Problem> {
    app.join_game(&code, &ip).await
}

#[tauri::command]
fn play(app: Shared<'_>, board: usize, cell: usize) -> Result<(), Problem> {
    app.play(board, cell)
}

#[tauri::command]
fn rematch(app: Shared<'_>) -> Result<(), Problem> {
    app.rematch()
}

#[tauri::command]
fn leave(app: Shared<'_>) {
    app.leave()
}

#[tauri::command]
fn get_view(app: Shared<'_>) -> Option<View> {
    app.view()
}

/// Matches the window frame to the theme picked in the interface; `None` follows the system.
#[tauri::command]
fn set_theme(window: WebviewWindow, theme: Option<String>) {
    let theme = match theme.as_deref() {
        Some("dark") => Some(Theme::Dark),
        Some("light") => Some(Theme::Light),
        _ => None,
    };
    let _ = window.set_theme(theme);
}

/// Starts the desktop app.
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            app.manage(App::new(TauriUi(app.handle().clone())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_local,
            host_game,
            find_host,
            join_game,
            play,
            rematch,
            leave,
            get_view,
            set_theme
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
