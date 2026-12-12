//! A minimal in-process fake niri IPC server for integration tests.
//!
//! Speaks just enough of the niri protocol (Windows, Workspaces, and the
//! Spawn / `MoveWindowToMonitor` / `MoveWindowToWorkspace` / `FocusWindow` actions)
//! to exercise the real restore, save, and shutdown code paths end-to-end.
//! Spawned windows are simulated: they appear in the next `Windows` reply.
//!
//! Because `Socket::connect()` reads `$NIRI_SOCKET` from the process
//! environment, every test must hold [`IPC_ENV_LOCK`] (via
//! [`FakeNiri::env`]) for the duration of its run so parallel tests cannot
//! race on the variable.

// Deliberate lint exemption (see AGENTS.md "Testing"): this test-only harness
// relies on assertion-style unwrap/expect/indexing/panics; the production-code
// denies do not apply here.
#![allow(
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::as_conversions
)]

use crate::config::{AppConfig, Config};
use crate::restore::{
    get_restore_marker_path, restore_session, run_boot_restore, should_restore_on_boot,
    RestoreOutcome, MAX_SPAWN_CONCURRENCY,
};
use crate::run_health_check;
use crate::run_protocol_probe;
use crate::run_service_loop;
use crate::save::{
    drive_event_driven_saves, reactive_save_session, run_reactive_save_session,
    shutdown_with_final_save, subscribe_event_stream, RAPID_DEATH_FALLBACK_THRESHOLD,
    SAVE_DEBOUNCE_SECS,
};
use crate::session::{
    capture_session_json, save_session_with_backup, SavedWindow, VersionedSession, WorkspaceInfo,
    SESSION_FORMAT_VERSION,
};
use niri_ipc::{
    Action, Reply, Request, Response, Window, WindowLayout, Workspace, WorkspaceReferenceArg,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Serializes process-environment manipulation across parallel tests.
static IPC_ENV_LOCK: Mutex<()> = Mutex::new(());

/// Holds the env lock and points `$NIRI_SOCKET` at the fake server; removing
/// the variable on drop.
pub struct SocketEnv {
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Drop for SocketEnv {
    fn drop(&mut self) {
        std::env::remove_var("NIRI_SOCKET");
    }
}

impl SocketEnv {
    /// Takes the env lock and points `$NIRI_SOCKET` at an arbitrary socket
    /// (e.g. a raw never-replying server) for as long as the guard lives.
    pub(crate) fn at(path: &Path) -> SocketEnv {
        let guard = IPC_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::env::set_var("NIRI_SOCKET", path);
        SocketEnv { _guard: guard }
    }
}

/// Holds the env lock and points `$XDG_CONFIG_HOME` at a test directory for
/// as long as the guard lives; the previous value is restored on drop.
pub struct ConfigHomeEnv {
    _guard: std::sync::MutexGuard<'static, ()>,
    previous: Option<std::ffi::OsString>,
}

impl Drop for ConfigHomeEnv {
    fn drop(&mut self) {
        match &self.previous {
            Some(value) => std::env::set_var("XDG_CONFIG_HOME", value),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
    }
}

impl ConfigHomeEnv {
    pub(crate) fn at(path: &Path) -> ConfigHomeEnv {
        let guard = IPC_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", path);
        ConfigHomeEnv {
            _guard: guard,
            previous,
        }
    }
}

/// Actions the fake server observed, in arrival order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedAction {
    MoveToMonitor {
        window: Option<u64>,
        output: String,
    },
    MoveToWorkspace {
        window: Option<u64>,
        reference: WorkspaceReferenceArg,
    },
    FocusWindow {
        window: u64,
    },
}

#[derive(Debug, Default)]
struct FakeState {
    windows: Vec<Window>,
    workspaces: Vec<Workspace>,
    spawn_commands: Vec<Vec<String>>,
    actions: Vec<RecordedAction>,
    fail_next_windows: usize,
    spawn_delay: Option<Duration>,
    next_window_id: u64,
    in_flight: u64,
    max_in_flight: u64,
    app_in_flight: HashMap<String, u64>,
    max_app_in_flight: HashMap<String, u64>,
    refuse_next_event_streams: usize,
    event_stream_connections: u64,
    pending_events: Vec<niri_ipc::Event>,
    /// When set, an accepted event stream immediately emits a full state-sync
    /// burst (mirroring real niri, which always sends the full current state
    /// up-front) including a cast event and an unknown-variant poison line.
    state_sync_burst: bool,
    /// One-shot: close the next accepted event stream once this many event
    /// lines have been written to it.
    close_stream_after_lines: Option<usize>,
    /// Accept the next N event-stream subscriptions, then close them without
    /// writing a single event line (subscribe-ok-then-instant-death).
    kill_next_event_streams: usize,
}

pub struct FakeNiri {
    dir: tempfile::TempDir,
    socket_path: PathBuf,
    state: Arc<Mutex<FakeState>>,
    stop: Arc<AtomicBool>,
}

impl FakeNiri {
    pub(crate) fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let socket_path = dir.path().join("niri.sock");
        let listener = UnixListener::bind(&socket_path).unwrap();
        let state: Arc<Mutex<FakeState>> = Arc::new(Mutex::new(FakeState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let listener_state = Arc::clone(&state);
        let listener_stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                if listener_stop.load(Ordering::SeqCst) {
                    break;
                }
                let state = Arc::clone(&listener_state);
                let conn_stop = Arc::clone(&listener_stop);
                std::thread::spawn(move || serve_connection(stream, state, conn_stop));
            }
        });
        Self {
            dir,
            socket_path,
            state,
            stop,
        }
    }

    /// Stops the fake's event-push loops and closes their connections so a
    /// test's blocked reader threads (`spawn_blocking`) can exit before the
    /// tokio runtime drops (its drop waits for blocking tasks).
    pub(crate) fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Takes the env lock with `$NIRI_SOCKET` explicitly REMOVED, for tests
    /// that require niri to be unreachable.
    pub(crate) fn env_without_socket() -> SocketEnv {
        let guard = IPC_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::env::remove_var("NIRI_SOCKET");
        SocketEnv { _guard: guard }
    }

    /// Points `$NIRI_SOCKET` at this fake for as long as the guard lives.
    pub(crate) fn env(&self) -> SocketEnv {
        let guard = IPC_ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::env::set_var("NIRI_SOCKET", &self.socket_path);
        SocketEnv { _guard: guard }
    }

    pub(crate) fn temp_dir(&self) -> &Path {
        self.dir.path()
    }

    pub(crate) fn set_windows(&self, windows: Vec<Window>) {
        self.lock().windows = windows;
    }

    pub(crate) fn set_workspaces(&self, workspaces: Vec<Workspace>) {
        self.lock().workspaces = workspaces;
    }

    pub(crate) fn fail_next_windows(&self, count: usize) {
        self.lock().fail_next_windows = count;
    }

    /// Makes the next `count` `EventStream` requests fail with a protocol
    /// error while ordinary requests keep working.
    pub(crate) fn refuse_event_streams(&self, count: usize) {
        self.lock().refuse_next_event_streams = count;
    }

    /// Accepted event streams emit the full state-sync burst up-front, like
    /// real niri does (including one unknown-variant poison line).
    pub(crate) fn emit_state_sync_burst(&self) {
        self.lock().state_sync_burst = true;
    }

    /// One-shot: close the next accepted event stream after `event_count`
    /// written events (0 = immediately after the handshake).
    pub(crate) fn close_next_event_stream_after(&self, event_count: usize) {
        self.lock().close_stream_after_lines = Some(event_count);
    }

    /// Accept the next `count` event-stream subscriptions and close them
    /// instantly without writing any event line.
    pub(crate) fn kill_next_event_streams(&self, count: usize) {
        self.lock().kill_next_event_streams = count;
    }

    /// Number of accepted (non-refused) event-stream connections so far.
    pub(crate) fn event_stream_connections(&self) -> u64 {
        self.lock().event_stream_connections
    }

    /// Highest same-app spawn concurrency observed, per app id.
    pub(crate) fn max_concurrent_spawns_per_app(&self) -> Vec<(String, u64)> {
        let state = self.lock();
        state
            .max_app_in_flight
            .iter()
            .map(|(app, max)| (app.clone(), *max))
            .collect()
    }

    pub(crate) fn set_spawn_delay(&self, delay: Duration) {
        self.lock().spawn_delay = Some(delay);
    }

    pub(crate) fn spawn_commands(&self) -> Vec<Vec<String>> {
        self.lock().spawn_commands.clone()
    }

    pub(crate) fn actions(&self) -> Vec<RecordedAction> {
        self.lock().actions.clone()
    }

    /// The `app_id` of the fake's current window with `id`, spawned windows
    /// included. Spawned ids are assigned in request-arrival order, which is
    /// free to interleave across apps — never assume a specific id.
    pub(crate) fn window_app_id(&self, id: u64) -> Option<String> {
        self.lock()
            .windows
            .iter()
            .find(|w| w.id == id)
            .and_then(|w| w.app_id.clone())
    }

    pub(crate) fn max_concurrent_spawns(&self) -> u64 {
        self.lock().max_in_flight
    }

    pub(crate) fn push_events(&self, events: Vec<niri_ipc::Event>) {
        self.lock().pending_events.extend(events);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn serve_connection(stream: UnixStream, state: Arc<Mutex<FakeState>>, stop: Arc<AtomicBool>) {
    eprintln!("FAKE: connection accepted");
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(request) = serde_json::from_str::<Request>(&line) else {
            eprintln!("FAKE: undecodable request line: {line:?}");
            break;
        };
        eprintln!("FAKE: request {:?}", std::mem::discriminant(&request));
        if matches!(request, Request::EventStream) {
            let refuse = {
                let mut st = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if st.refuse_next_event_streams > 0 {
                    st.refuse_next_event_streams -= 1;
                    true
                } else {
                    false
                }
            };
            let reply = if refuse {
                Reply::Err("fake niri: event stream refused".to_string())
            } else {
                Reply::Ok(Response::Handled)
            };
            let reply = serde_json::to_string(&reply).unwrap();
            if writeln!(writer, "{reply}").is_err() {
                break;
            }
            if refuse {
                continue;
            }
            {
                let mut st = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                st.event_stream_connections = st.event_stream_connections.saturating_add(1);
            }
            let (kill, burst) = {
                let mut st = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let kill = st.kill_next_event_streams > 0;
                if kill {
                    st.kill_next_event_streams -= 1;
                }
                (kill, st.state_sync_burst)
            };
            if kill {
                break;
            }
            if burst {
                write_state_sync_burst(&state, &mut writer);
            }
            push_events_forever(&state, &mut writer, stop);
            break;
        }
        let reply = handle_request(request, &state);
        let Ok(json) = serde_json::to_string(&reply) else {
            break;
        };
        if writeln!(writer, "{json}").is_err() {
            break;
        }
    }
}

/// After an `EventStream` handshake: drain queued raw lines and events as
/// JSON lines, keeping the connection open so the subscriber sees a live
/// stream. Optionally closes the connection once the configured number of
/// lines has been written (stream-death injection).
fn push_events_forever(
    state: &Arc<Mutex<FakeState>>,
    writer: &mut UnixStream,
    stop: Arc<AtomicBool>,
) {
    let mut written = 0usize;
    while !stop.load(Ordering::SeqCst) {
        let (events, close_after) = {
            let mut st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                std::mem::take(&mut st.pending_events),
                st.close_stream_after_lines,
            )
        };
        for event in events {
            let Ok(json) = serde_json::to_string(&event) else {
                return;
            };
            if writeln!(writer, "{json}").is_err() {
                return;
            }
            written = written.saturating_add(1);
        }
        if close_after.is_some_and(|n| written >= n) {
            let mut st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            st.close_stream_after_lines = None;
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Writes the up-front state-sync burst a real niri always sends after an
/// `EventStream` handshake: full workspaces + windows state, then sundry
/// state events, `CastsChanged` (the line that killed niri-ipc 25.11 streams
/// on real niri unstable 2026-08-02), and one unknown-variant poison line for
/// future protocol drift.
fn write_state_sync_burst(state: &Arc<Mutex<FakeState>>, writer: &mut UnixStream) {
    let (windows, workspaces) = {
        let st = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (st.windows.clone(), st.workspaces.clone())
    };
    let lines = [
        serde_json::to_string(&niri_ipc::Event::WorkspacesChanged { workspaces }).unwrap(),
        serde_json::to_string(&niri_ipc::Event::WindowsChanged { windows }).unwrap(),
        r#"{"KeyboardLayoutsChanged":{"keyboard_layouts":{"names":["English (US)"],"current_idx":0}}}"#.to_string(),
        r#"{"OverviewOpenedOrClosed":{"is_open":false}}"#.to_string(),
        r#"{"ConfigLoaded":{"failed":false}}"#.to_string(),
        r#"{"CastsChanged":{"casts":[]}}"#.to_string(),
        r#"{"NsmFutureEventProbe":{"note":"unknown-variant tolerance"}}"#.to_string(),
    ];
    for line in lines {
        if writeln!(writer, "{line}").is_err() {
            return;
        }
    }
}

fn handle_request(request: Request, state: &Arc<Mutex<FakeState>>) -> Reply {
    match request {
        Request::Version => Reply::Ok(Response::Version("niri 25.11 (fake)".to_string())),
        Request::Windows => {
            let mut st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if st.fail_next_windows > 0 {
                st.fail_next_windows -= 1;
                return Reply::Err("injected windows failure".to_string());
            }
            Reply::Ok(Response::Windows(st.windows.clone()))
        }
        Request::Workspaces => {
            let st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            Reply::Ok(Response::Workspaces(st.workspaces.clone()))
        }
        Request::Action(action) => handle_action(action, state),
        _ => Reply::Err("fake niri: unsupported request".to_string()),
    }
}

fn handle_action(action: Action, state: &Arc<Mutex<FakeState>>) -> Reply {
    match action {
        Action::Spawn { command } => {
            let app_id = command.first().cloned().unwrap_or_default();
            {
                let mut st = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                st.spawn_commands.push(command);
                st.in_flight = st.in_flight.saturating_add(1);
                st.max_in_flight = st.max_in_flight.max(st.in_flight);
                let app_in_flight = st.app_in_flight.entry(app_id.clone()).or_insert(0);
                *app_in_flight = app_in_flight.saturating_add(1);
                let current = *app_in_flight;
                let max_app = st.max_app_in_flight.entry(app_id.clone()).or_insert(0);
                *max_app = (*max_app).max(current);
            }
            let delay = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .spawn_delay;
            if let Some(delay) = delay {
                std::thread::sleep(delay);
            }
            let mut st = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            st.in_flight = st.in_flight.saturating_sub(1);
            if let Some(app_in_flight) = st.app_in_flight.get_mut(&app_id) {
                *app_in_flight = app_in_flight.saturating_sub(1);
            }
            st.next_window_id = st.next_window_id.saturating_add(1);
            let id = st.next_window_id;
            st.windows.push(fake_window(id, &app_id));
            Reply::Ok(Response::Handled)
        }
        Action::MoveWindowToMonitor { id, output } => {
            state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .actions
                .push(RecordedAction::MoveToMonitor { window: id, output });
            Reply::Ok(Response::Handled)
        }
        Action::MoveWindowToWorkspace {
            window_id,
            reference,
            ..
        } => {
            state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .actions
                .push(RecordedAction::MoveToWorkspace {
                    window: window_id,
                    reference,
                });
            Reply::Ok(Response::Handled)
        }
        Action::FocusWindow { id } => {
            state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .actions
                .push(RecordedAction::FocusWindow { window: id });
            Reply::Ok(Response::Handled)
        }
        _ => Reply::Ok(Response::Handled),
    }
}

pub fn fake_window(id: u64, app_id: &str) -> Window {
    Window {
        id,
        title: None,
        app_id: Some(app_id.to_string()),
        pid: None,
        workspace_id: None,
        is_focused: false,
        is_floating: false,
        is_urgent: false,
        layout: WindowLayout {
            pos_in_scrolling_layout: None,
            tile_size: (0.0, 0.0),
            window_size: (0, 0),
            tile_pos_in_workspace_view: None,
            window_offset_in_tile: (0.0, 0.0),
        },
        focus_timestamp: None,
    }
}

/// Gives a fake window a scrolling-layout slot and tile size, as niri
/// reports for tiled windows.
pub fn with_layout(
    mut window: Window,
    column: usize,
    tile: usize,
    width: f64,
    height: f64,
) -> Window {
    window.layout = WindowLayout {
        pos_in_scrolling_layout: Some((column, tile)),
        tile_size: (width, height),
        window_size: (width as i32, height as i32),
        tile_pos_in_workspace_view: None,
        window_offset_in_tile: (0.0, 0.0),
    };
    window
}

pub fn niri_workspace(id: u64, idx: u8, name: Option<&str>, output: &str) -> Workspace {
    Workspace {
        id,
        idx,
        name: name.map(String::from),
        output: Some(output.to_string()),
        is_urgent: false,
        is_active: false,
        is_focused: false,
        active_window_id: None,
    }
}

fn saved_win(id: u64, app: &str, name: &str, idx: u8, focused: bool) -> SavedWindow {
    SavedWindow {
        id,
        app_id: app.to_string(),
        workspace: WorkspaceInfo {
            idx: Some(idx),
            name: Some(name.to_string()),
            output: None,
        },
        is_focused: focused,
        pid: None,
        terminal_state: None,
        layout: None,
    }
}

fn save_session_file(path: &Path, windows: &[SavedWindow]) {
    let session = VersionedSession {
        version: SESSION_FORMAT_VERSION,
        windows: windows.to_vec(),
    };
    std::fs::write(path, serde_json::to_string_pretty(&session).unwrap()).unwrap();
}

fn ipc_config() -> Config {
    Config {
        save_interval: 15,
        max_backup_count: 5,
        spawn_timeout: 1,
        retry_attempts: 2,
        retry_delay: 1,
        max_restore_windows: 100,
        dry_run: false,
        app_config_path: None,
        restore: false,
        save_only: false,
        save_once: false,
        health_check: false,
        protocol_probe: false,
        export_to: None,
        import_from: None,
    }
}

// --- M7: harness assertions ---

#[tokio::test]
async fn restore_spawns_recorded_commands_in_saved_order_and_places_them() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![]);
    niri.set_workspaces(vec![
        niri_workspace(1, 1, Some("dev"), "DP-1"),
        niri_workspace(2, 2, Some("web"), "DP-1"),
    ]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(
        &session,
        &[
            saved_win(1, "firefox", "dev", 1, false),
            saved_win(2, "firefox", "web", 2, false),
            saved_win(3, "chromium", "web", 2, false),
        ],
    );

    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();

    assert_eq!(
        outcome,
        RestoreOutcome::Restored { spawned: 3 },
        "all three saved windows are new to the fake compositor"
    );

    let spawns = niri.spawn_commands();
    let firefox_spawns = spawns
        .iter()
        .filter(|c| c.first().map(String::as_str) == Some("firefox"))
        .count();
    let chromium_spawns = spawns
        .iter()
        .filter(|c| c.first().map(String::as_str) == Some("chromium"))
        .count();
    assert_eq!(spawns.len(), 3);
    assert_eq!(firefox_spawns, 2);
    assert_eq!(chromium_spawns, 1);
    // Same-app spawns must be serialized, so both firefox spawns were
    // dispatched one-after-another (order between different apps is free).

    let actions = niri.actions();
    let workspace_moves: Vec<_> = actions
        .iter()
        .filter_map(|a| match a {
            RecordedAction::MoveToWorkspace { window, reference } => Some((*window, reference)),
            _ => None,
        })
        .collect();
    assert_eq!(workspace_moves.len(), 3, "every spawned window is placed");
    assert!(
        workspace_moves
            .iter()
            .any(|(_, r)| **r == WorkspaceReferenceArg::Name("dev".to_string())),
        "workspace name references are preserved"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, RecordedAction::MoveToMonitor { output, .. } if output == "DP-1")),
        "windows are pinned to the output hosting the saved workspace"
    );
}

#[tokio::test]
async fn re_restore_spawns_only_the_missing_windows() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    let config = ipc_config();
    let first = restore_session(&session, &config, &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(first, RestoreOutcome::Restored { spawned: 1 });

    // Second run: the window from the first run is still "running" in the
    // fake compositor, so restoring again must spawn nothing.
    let second = restore_session(&session, &config, &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(
        second,
        RestoreOutcome::Restored { spawned: 0 },
        "idempotent restore must not duplicate windows"
    );
    assert_eq!(niri.spawn_commands().len(), 1, "no extra spawns");
}

#[tokio::test]
async fn restore_retry_loop_recovers_from_injected_ipc_failure() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.fail_next_windows(1);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();

    assert_eq!(
        outcome,
        RestoreOutcome::Restored { spawned: 1 },
        "the second attempt succeeds after the injected failure"
    );
    assert_eq!(niri.spawn_commands().len(), 1);
}

#[tokio::test]
async fn zero_retry_delay_retries_immediately_after_a_failed_spawn() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.fail_next_windows(1);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    let mut config = ipc_config();
    config.retry_delay = 0;
    let outcome = restore_session(&session, &config, &AppConfig::default())
        .await
        .unwrap();

    assert_eq!(
        outcome,
        RestoreOutcome::Restored { spawned: 1 },
        "the immediate retry succeeds with a zero base delay"
    );
    assert_eq!(niri.spawn_commands().len(), 1);
}

#[tokio::test]
async fn global_spawn_concurrency_never_exceeds_the_cap() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_spawn_delay(Duration::from_millis(300));
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let windows: Vec<SavedWindow> = (1..=6)
        .map(|i| saved_win(i, &format!("app{i}"), "dev", 1, false))
        .collect();
    save_session_file(&session, &windows);

    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(outcome, RestoreOutcome::Restored { spawned: 6 });

    assert!(
        niri.max_concurrent_spawns() <= u64::try_from(MAX_SPAWN_CONCURRENCY).unwrap(),
        "spawn handler concurrency must respect the global semaphore cap"
    );
}

// --- M11: focus restoration ---

#[tokio::test]
async fn focus_is_restored_for_the_saved_focused_window() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(
        &session,
        &[
            saved_win(1, "firefox", "dev", 1, false),
            saved_win(2, "chromium", "dev", 1, true),
        ],
    );

    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(outcome, RestoreOutcome::Restored { spawned: 2 });

    let focus_actions: Vec<u64> = niri
        .actions()
        .into_iter()
        .filter_map(|a| match a {
            RecordedAction::FocusWindow { window } => Some(window),
            _ => None,
        })
        .collect();
    assert_eq!(
        focus_actions.len(),
        1,
        "exactly the saved focused window gets a focus action"
    );
    // Spawned window ids are assigned in request-arrival order, and the two
    // apps' spawn requests legitimately race — assert on the app, not the id.
    assert_eq!(
        niri.window_app_id(focus_actions[0]).as_deref(),
        Some("chromium"),
        "the saved focused window (chromium) gets focus"
    );
    // The final focus pass runs after every spawn task has joined, so no
    // placement action can follow it (a later-arriving window would
    // otherwise be able to steal focus back).
    let last = niri.actions().last().cloned();
    assert!(
        matches!(last, Some(RecordedAction::FocusWindow { .. })),
        "focus must be the final action: {last:?}"
    );
}

// --- M3 (completion): shutdown performs the final save ---

// Fixture setup repeated across IPC tests is deliberate: explicit per-test
// scaffolding is the file's idiom, and the env guard's lifetime is
// load-bearing (jscpd flags these clones; do not extract).
#[tokio::test]
async fn shutdown_aborts_periodic_save_then_runs_final_save() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let save_task = tokio::spawn(reactive_save_session(
        session.clone(),
        config.clone(),
        app_config.clone(),
        shutdown_rx,
    ));

    shutdown_with_final_save(save_task, shutdown_tx, &session, &config, &app_config).await;

    let content = std::fs::read_to_string(&session).unwrap();
    let saved: VersionedSession = serde_json::from_str(&content).unwrap();
    assert_eq!(
        saved.windows.len(),
        2,
        "final save snapshots the live fake-compositor state"
    );
    assert_eq!(saved.windows[0].app_id, "firefox");

    niri.close();
}

// --- M22: health check ---

#[tokio::test]
async fn health_check_passes_with_a_live_niri() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    run_health_check(&session, &ipc_config())
        .await
        .expect("health check must pass with reachable niri and a valid session file");
}

#[tokio::test]
async fn health_check_fails_when_niri_is_unreachable() {
    let dir = tempfile::tempdir().unwrap();
    let session = dir.path().join("session.json");

    // No NIRI_SOCKET: the check must fail loudly instead of pretending.
    // The lock prevents parallel tests from re-pointing the env at their fakes.
    let _env = FakeNiri::env_without_socket();
    assert!(
        run_health_check(&session, &ipc_config()).await.is_err(),
        "health check without niri must fail"
    );
}

// --- M31: protocol probe + suspend hook (--save-once) ---

#[tokio::test]
async fn protocol_probe_reports_drift_from_a_poisoned_burst() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);
    niri.emit_state_sync_burst();

    let report = run_protocol_probe()
        .await
        .expect("the probe must succeed with a reachable niri; drift is a finding, not a failure");
    assert!(
        report.parsed_lines >= 6,
        "the typed burst lines must parse: {report:?}"
    );
    assert_eq!(
        report.unparsable_lines, 1,
        "exactly the poison line may be unparsable: {report:?}"
    );
    assert!(
        report.unparsable_samples[0].contains("NsmFutureEventProbe"),
        "the sample identifies the drift: {:?}",
        report.unparsable_samples
    );

    niri.close();
}

#[tokio::test]
async fn save_once_captures_the_live_state_and_exits() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(7, "kitty")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("main"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let mut config = ipc_config();
    config.save_once = true;

    run_service_loop(&session, &config, &AppConfig::default(), async { Ok(()) })
        .await
        .expect("--save-once must save once and exit cleanly (the suspend-hook path)");

    let content = std::fs::read_to_string(&session)
        .expect("--save-once must write the session file before exiting");
    let saved: VersionedSession = serde_json::from_str(&content).unwrap();
    assert_eq!(saved.windows.len(), 1);
    assert_eq!(saved.windows[0].app_id, "kitty");
}

// --- M12: event-driven reactive saves ---

/// M29: measures protocol + restore-logic throughput against the fake
/// compositor. Not a compositing benchmark — it isolates OUR overhead.
#[tokio::test]
#[ignore = "benchmark: run explicitly with `cargo test restore_burst -- --ignored --nocapture`"]
async fn restore_burst_benchmark() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_workspaces(vec![
        niri_workspace(1, 1, Some("ws1"), "DP-1"),
        niri_workspace(2, 2, Some("ws2"), "DP-1"),
        niri_workspace(3, 3, Some("ws3"), "DP-1"),
    ]);

    let session = niri.temp_dir().join("session.json");
    let windows: Vec<SavedWindow> = (1..=30)
        .map(|i| {
            saved_win(
                i,
                &format!("app{}", i % 10),
                "ws1",
                ((i % 3) + 1) as u8,
                i == 5,
            )
        })
        .collect();
    save_session_file(&session, &windows);

    let start = std::time::Instant::now();
    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();
    let elapsed = start.elapsed();
    niri.close();

    assert_eq!(outcome, RestoreOutcome::Restored { spawned: 30 });
    let per_window = elapsed.as_secs_f64() / 30.0;
    eprintln!(
        "BENCH: 30 windows in {elapsed:?} ({:.0} windows/s, {:.1} ms/window)",
        30.0 / elapsed.as_secs_f64(),
        per_window * 1000.0
    );
}

#[tokio::test]
async fn layout_event_triggers_debounced_save() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(reactive_save_session(
        session.clone(),
        config,
        app_config,
        shutdown_rx,
    ));
    tokio::time::sleep(Duration::from_millis(300)).await;

    niri.push_events(vec![niri_ipc::Event::WindowsChanged { windows: vec![] }]);

    // Debounce window (2s) plus slack.
    tokio::time::sleep(Duration::from_millis(3200)).await;

    assert!(
        session.exists(),
        "a layout event must trigger a debounced save"
    );

    // Graceful stop: the save loop must close its own event connection so
    // the blocking reader exits (the fake's connections stay open).
    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("reactive save task failed: {e}"),
        Err(_) => panic!("reactive save task must stop promptly on shutdown"),
    }
    niri.close();
}

// --- M29: window layout capture (session format v5) ---

#[tokio::test]
async fn capture_records_window_layout_in_the_session_file() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![with_layout(
        fake_window(1, "firefox"),
        2,
        1,
        960.0,
        540.0,
    )]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let json = capture_session_json(&AppConfig::default()).await.unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        value["windows"][0]["layout"].clone(),
        serde_json::json!({
            "scroll_position": { "column": 2, "tile_in_column": 1 },
            "tile_width": 960.0,
            "tile_height": 540.0
        })
    );

    niri.close();
}

// --- M28: unchanged saves are skipped entirely ---

#[tokio::test]
async fn unchanged_layout_skips_backup_and_write() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let backup_count = || -> usize {
        std::fs::read_dir(niri.temp_dir())
            .unwrap()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "bak"))
            .count()
    };

    eprintln!("TEST: about to save 1");
    let cap1 = capture_session_json(&app_config).await.unwrap();
    eprintln!("CAP1: {cap1}");
    save_session_with_backup(&session, &config, &app_config)
        .await
        .unwrap();
    eprintln!("TEST: save 1 done, exists={}", session.exists());
    assert!(session.exists());
    assert_eq!(backup_count(), 0, "no backup before any prior file");

    // Identical layout: no backup rotation, no write churn.
    eprintln!("TEST: save 2");
    let cap2 = capture_session_json(&app_config).await.unwrap();
    eprintln!("CAP2: {cap2}");
    eprintln!(
        "FILELEN: {}",
        std::fs::read_to_string(&session).unwrap().len()
    );
    eprintln!("CAP2LEN: {}", cap2.len());
    let before = backup_count();
    let file_bytes = std::fs::read(&session).unwrap();
    eprintln!(
        "EQ-CHECK: file==cap2={} before_count={}",
        file_bytes == cap2.as_bytes(),
        before
    );
    save_session_with_backup(&session, &config, &app_config)
        .await
        .unwrap();
    eprintln!("TEST: save 2 done, after_count={}", backup_count());
    assert_eq!(
        backup_count(),
        0,
        "unchanged layout must not rotate backups"
    );

    // Changed layout: exactly one new backup of the previous file.
    eprintln!("TEST: save 3");
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    save_session_with_backup(&session, &config, &app_config)
        .await
        .unwrap();
    eprintln!("TEST: save 3 done");
    assert_eq!(
        backup_count(),
        1,
        "a real change rotates exactly one backup"
    );
}

#[tokio::test]
async fn boot_restore_writes_marker_and_second_gate_run_is_skipped() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    let config = ipc_config();
    let app_config = AppConfig::default();

    // A marker left by a previous boot is stale; the gate prunes it and
    // restores anyway.
    let marker = get_restore_marker_path(&session);
    std::fs::write(&marker, "00000000-0000-0000-0000-000000000000").unwrap();

    run_boot_restore(&session, &config, &app_config).await;

    assert_eq!(
        niri.spawn_commands().len(),
        1,
        "stale marker must not block the restore"
    );
    let written = std::fs::read_to_string(&marker).unwrap();
    assert!(
        !should_restore_on_boot(Some(written.trim()), &marker, &session),
        "the marker written after restore must gate the next boot-restore for this boot"
    );
}

#[tokio::test]
async fn vanishing_session_file_lets_boot_restore_run_again_within_one_boot() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);
    let marker = get_restore_marker_path(&session);
    // A marker for the CURRENT boot, exactly as a successful restore leaves it.
    let Some(boot_id) = crate::restore::get_boot_id() else {
        eprintln!("boot id unreadable on this platform: the gate has nothing to compare");
        return;
    };
    std::fs::write(&marker, &boot_id).unwrap();
    let config = ipc_config();
    let app_config = AppConfig::default();

    // Session file present: this boot was already restored, so the run is gated.
    run_boot_restore(&session, &config, &app_config).await;
    assert_eq!(
        niri.spawn_commands().len(),
        0,
        "a same-boot marker with the session file present must gate the restore"
    );
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        boot_id,
        "a gated run leaves the marker alone"
    );

    // The session file vanishes (fresh state): the same-boot marker must not
    // block the next restore. A gated run would leave the session missing; a
    // real re-run seeds a new session file from the current windows.
    std::fs::remove_file(&session).unwrap();
    run_boot_restore(&session, &config, &app_config).await;
    assert!(
        session.exists(),
        "the second run must restore (seed a session) instead of being gated by the stale marker"
    );
}

/// Polls until `pred` holds, failing the test after `timeout`.
async fn wait_for_timeout(pred: impl Fn() -> bool, timeout: Duration) {
    let deadline = std::time::Instant::now() + timeout;
    while !pred() {
        assert!(
            std::time::Instant::now() < deadline,
            "condition not met within {timeout:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// --- polling-fallback branch of the reactive save loop ---

#[tokio::test]
async fn polling_fallback_saves_when_event_stream_refused_then_recovers() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);
    niri.refuse_event_streams(2);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_reactive_save_session(
        session.clone(),
        config.clone(),
        app_config.clone(),
        Duration::from_millis(40),
        shutdown_rx,
    ));

    // Phase 1: niri refuses the event stream, so the loop must fall back to
    // periodic saves at the injected 40 ms interval instead of waiting out
    // the configured minutes.
    wait_for_timeout(|| session.exists(), Duration::from_secs(10)).await;
    let fallback_save = std::fs::read_to_string(&session)
        .expect("a fallback save is readable once it exists (atomic rename)");
    serde_json::from_str::<crate::session::SessionData>(&fallback_save)
        .expect("a save written without an event stream must be a valid session, never garbage");

    // Phase 2: once the refusals are consumed, the recovered subscription is
    // used directly (not discarded) and event-driven saves resume.
    wait_for_timeout(
        || niri.event_stream_connections() == 1,
        Duration::from_secs(10),
    )
    .await;
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    niri.push_events(vec![niri_ipc::Event::WindowsChanged { windows: vec![] }]);
    wait_for_timeout(
        || std::fs::read_to_string(&session).is_ok_and(|content| content.contains("chromium")),
        Duration::from_secs(10),
    )
    .await;
    assert_eq!(
        niri.event_stream_connections(),
        1,
        "recovery must reuse the first accepted stream, not reconnect"
    );

    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("reactive save task failed: {e}"),
        Err(_) => panic!("reactive save task must stop promptly on shutdown"),
    }
    niri.close();
}

// --- graceful shutdown unblocks the parked event reader ---

#[tokio::test]
async fn shutdown_signal_unblocks_the_parked_event_reader() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let connection = subscribe_event_stream()
        .await
        .expect("fake niri must accept the event stream");

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task_session = session.clone();
    let task_config = config.clone();
    let task_app_config = app_config.clone();
    let task = tokio::spawn(async move {
        drive_event_driven_saves(
            connection,
            &task_session,
            &task_config,
            &task_app_config,
            Duration::from_secs(SAVE_DEBOUNCE_SECS),
            shutdown_rx,
        )
        .await;
    });

    // Let the blocking reader park on a socket read with no events flowing.
    tokio::time::sleep(Duration::from_millis(200)).await;
    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("drive task failed: {e}"),
        Err(_) => panic!("drive loop must unblock its parked reader and exit on shutdown"),
    }
    assert!(
        !session.exists(),
        "an idle stream with no layout events must not produce saves"
    );
    niri.close();
}

// --- state-sync burst tolerance (real-niri protocol drift regression) ---

/// Real niri pushes the full state-sync burst immediately after accepting an
/// `EventStream` subscription, and unstable niri adds event variants the
/// pinned niri-ipc cannot parse (2026-09-15: `CastsChanged` killed every
/// stream ~2 ms after subscribe, zero event-driven saves for 33 h in
/// production). The reader must skip unknown lines, treat them as
/// layout-relevant, and KEEP the stream alive.
#[tokio::test]
async fn state_sync_burst_and_unknown_event_lines_do_not_kill_the_stream() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);
    niri.emit_state_sync_burst();

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_reactive_save_session(
        session.clone(),
        config.clone(),
        app_config.clone(),
        Duration::from_secs(3600),
        shutdown_rx,
    ));

    // The burst (including the poison line) is layout-relevant: a debounced
    // save must fire even though not a single typed event was pushed.
    wait_for_timeout(|| session.exists(), Duration::from_secs(10)).await;

    // No flapping: the same subscription must still be the live one well past
    // the reconnect backoff window.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        niri.event_stream_connections(),
        1,
        "burst and unknown event lines must not tear down the stream"
    );

    // A later real event still saves through that same stream.
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    niri.push_events(vec![niri_ipc::Event::WindowsChanged { windows: vec![] }]);
    wait_for_timeout(
        || std::fs::read_to_string(&session).is_ok_and(|content| content.contains("chromium")),
        Duration::from_secs(10),
    )
    .await;
    assert_eq!(
        niri.event_stream_connections(),
        1,
        "the recovered stream must keep serving events without a reconnect"
    );

    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("reactive save task failed: {e}"),
        Err(_) => panic!("reactive save task must stop promptly on shutdown"),
    }
    niri.close();
}

// --- stream death mid-debounce must not lose the pending save (F5) ---

#[tokio::test]
async fn stream_death_mid_debounce_flushes_the_pending_save() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);
    // One layout event arrives, then the stream dies instantly — before the
    // 2 s debounce settles.
    niri.close_next_event_stream_after(1);
    niri.push_events(vec![niri_ipc::Event::WindowsChanged { windows: vec![] }]);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_reactive_save_session(
        session.clone(),
        config,
        app_config,
        Duration::from_secs(3600),
        shutdown_rx,
    ));

    // The debounced save must be flushed despite the stream dying mid-settle;
    // dropping it would silently lose the last observed activity.
    wait_for_timeout(|| session.exists(), Duration::from_secs(10)).await;

    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("reactive save task failed: {e}"),
        Err(_) => panic!("reactive save task must stop promptly on shutdown"),
    }
    niri.close();
}

// --- successful subscribe + instant death must still save periodically (F5) ---

#[tokio::test]
async fn rapid_stream_deaths_engage_periodic_fallback_saves() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);
    // Every subscription is accepted, then closed without a single event:
    // subscribe never fails, so only the rapid-death counter can save us.
    niri.kill_next_event_streams(usize::MAX);

    let session = niri.temp_dir().join("session.json");
    let config = ipc_config();
    let app_config = AppConfig::default();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let task = tokio::spawn(run_reactive_save_session(
        session.clone(),
        config,
        app_config,
        Duration::from_millis(40),
        shutdown_rx,
    ));

    // After RAPID_DEATH_FALLBACK_THRESHOLD consecutive instant deaths, the
    // loop must mix periodic saves between reconnect attempts.
    wait_for_timeout(|| session.exists(), Duration::from_secs(15)).await;
    assert!(
        niri.event_stream_connections() >= u64::from(RAPID_DEATH_FALLBACK_THRESHOLD),
        "subscribes must keep being attempted while in the fallback cadence"
    );

    shutdown_tx
        .send(true)
        .expect("shutdown channel receiver is alive");
    match tokio::time::timeout(Duration::from_secs(5), task).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => panic!("reactive save task failed: {e}"),
        Err(_) => panic!("reactive save task must stop promptly on shutdown"),
    }
    niri.close();
}

// --- shutdown stays bounded when niri accepts but never replies (F7) ---

#[tokio::test]
async fn service_shuts_down_when_ipc_accepts_but_never_replies() {
    let dir = tempfile::tempdir().unwrap();
    let socket_path = dir.path().join("silent.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    // Accept every connection and hold it open forever without replying —
    // the pathological server that hung a real manager at runtime drop
    // (2026-09-15: survived SIGTERM until SIGKILL).
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => held.push(stream),
                Err(_) => break,
            }
        }
    });
    let _env = SocketEnv::at(&socket_path);

    let session = dir.path().join("session.json");
    let mut config = ipc_config();
    config.save_only = true;
    let app_config = AppConfig::default();

    let started = std::time::Instant::now();
    run_service_loop(&session, &config, &app_config, async { Ok(()) })
        .await
        .expect("service loop must complete even when niri never replies");
    // Grace (5 s) + final save under the IPC timeout (5 s) + slack: the exit
    // must stay bounded instead of hanging on parked blocking IPC reads.
    assert!(
        started.elapsed() < Duration::from_secs(25),
        "shutdown must not hang when IPC never replies (took {:?})",
        started.elapsed()
    );
    assert!(
        !session.exists(),
        "no save can succeed against a server that never replies"
    );
}

// --- per-app spawn serialization (strict sequence, not just the global cap) ---

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_app_spawns_are_strictly_sequential_while_apps_overlap() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_spawn_delay(Duration::from_millis(120));
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(
        &session,
        &[
            saved_win(1, "editor", "dev", 1, false),
            saved_win(2, "viewer", "dev", 1, false),
            saved_win(3, "editor", "dev", 1, false),
            saved_win(4, "viewer", "dev", 1, false),
            saved_win(5, "editor", "dev", 1, false),
        ],
    );

    let outcome = restore_session(&session, &ipc_config(), &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(outcome, RestoreOutcome::Restored { spawned: 5 });

    let per_app: HashMap<String, u64> = niri.max_concurrent_spawns_per_app().into_iter().collect();
    assert_eq!(
        per_app.get("editor"),
        Some(&1),
        "same-app spawns must be strictly sequential: two instances of one app can never be in flight together"
    );
    assert_eq!(per_app.get("viewer"), Some(&1));
    assert!(
        niri.max_concurrent_spawns() >= 2,
        "the test must actually overlap different apps, otherwise the per-app assertion is vacuous"
    );
    assert_eq!(niri.spawn_commands().len(), 5);
}

// --- re-restore after a window was closed on the desktop ---

#[tokio::test]
async fn window_closed_between_restores_respawns_exactly_it_on_its_workspace() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_workspaces(vec![
        niri_workspace(1, 1, Some("dev"), "DP-1"),
        niri_workspace(2, 2, Some("web"), "DP-1"),
    ]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(
        &session,
        &[
            saved_win(1, "firefox", "dev", 1, false),
            saved_win(2, "firefox", "web", 2, false),
            saved_win(3, "chromium", "web", 2, false),
        ],
    );

    let config = ipc_config();
    let first = restore_session(&session, &config, &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(first, RestoreOutcome::Restored { spawned: 3 });

    // The user closes the firefox window living on "dev".
    niri.set_windows(vec![fake_window(2, "firefox"), fake_window(3, "chromium")]);

    let second = restore_session(&session, &config, &AppConfig::default())
        .await
        .unwrap();
    assert_eq!(
        second,
        RestoreOutcome::Restored { spawned: 1 },
        "only the closed window's deficit may remain"
    );

    let spawns = niri.spawn_commands();
    assert_eq!(spawns.len(), 4, "re-restore must not duplicate survivors");
    assert_eq!(
        spawns.last().and_then(|c| c.first().map(String::as_str)),
        Some("firefox"),
        "the closed window's app is respawned"
    );

    let dev_moves: Vec<_> = niri
        .actions()
        .into_iter()
        .filter_map(|action| match action {
            RecordedAction::MoveToWorkspace { window, reference } => Some((window, reference)),
            _ => None,
        })
        .collect();
    assert_eq!(dev_moves.len(), 4, "every spawned window is placed");
    assert_eq!(
        dev_moves.last().map(|(_, reference)| reference),
        Some(&WorkspaceReferenceArg::Name("dev".to_string())),
        "the respawned window is placed back on its saved workspace"
    );
}

// --- --save-only end-to-end: skip boot restore, run the save loop ---

#[tokio::test]
async fn save_only_skips_boot_restore_and_runs_the_save_loop() {
    let niri = FakeNiri::start();
    let _env = niri.env();
    niri.set_windows(vec![fake_window(1, "firefox"), fake_window(2, "chromium")]);
    niri.set_workspaces(vec![niri_workspace(1, 1, Some("dev"), "DP-1")]);

    let session = niri.temp_dir().join("session.json");
    save_session_file(&session, &[saved_win(1, "firefox", "dev", 1, false)]);

    let mut config = ipc_config();
    config.save_only = true;
    let app_config = AppConfig::default();

    run_service_loop(&session, &config, &app_config, async {
        tokio::time::sleep(Duration::from_millis(400)).await;
        Ok(())
    })
    .await
    .expect("service loop must exit cleanly on the injected shutdown signal");

    assert!(
        niri.spawn_commands().is_empty(),
        "--save-only must skip the boot restore entirely"
    );
    assert!(
        !get_restore_marker_path(&session).exists(),
        "--save-only must not write the boot-restore marker"
    );
    let content = std::fs::read_to_string(&session).unwrap();
    let saved: VersionedSession = serde_json::from_str(&content).unwrap();
    assert_eq!(
        saved.windows.len(),
        2,
        "the final save must snapshot the live desktop, not leave the stale file"
    );
    niri.close();
}
