//! FORK (omnimodal): per-session credential pin and media-conversion toggle in the
//! composer toolbar, mirroring the deleted Electron fork's composer chips. Both
//! overrides live in session metadata (`credentialID` / `mediaConversion`, see
//! `packages/schema/src/session-metadata.ts`); the server honors them in model
//! resolution and media conversion. Packed `SessionInfo` rows do not retain
//! metadata, so this slot mirrors each session's record, fed by session events
//! and on-demand fetches, and writes go through read-modify-write jobs (the
//! server replaces the whole record).
//!
//! Labels are plain English on purpose: these chips are fork-only UI without
//! locale entries upstream.

use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

use opencode_kernel::{Feature, KernelBuilder, OverlayRegistration, Slot};
use opencode_kit::client::Server;
use opencode_kit::servers::ServerKey;
use opencode_ui::dialog::DialogSize;
use opencode_ui::palette::Pal;
use opencode_ui::widgets::{self, DialogKind, Fit};
use opencode_ui::focus::FocusExt;
use rune::{Cx, El, Icon, Tx, col, el, icon, text};
use serde_json::{Value, json};

use crate::App;
use crate::jobs::Apply;
use crate::shell::nav::route::Route;

const KEY_OVERLAY_ID: &str = "fork.key-dialog";
const KEY_ICON: Icon = Icon {
    name: "fork-key",
    view: 24.0,
    body: r#"<circle cx="8" cy="16" r="4.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M11.2 12.8 20 4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M16 8l3 3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};
const MEDIA_ICON: Icon = Icon {
    name: "fork-media",
    view: 24.0,
    body: r#"<path d="M4 8h12m0 0-3.5-3.5M16 8l-3.5 3.5M20 16H8m0 0 3.5-3.5M8 16l3.5 3.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

#[derive(Default)]
pub struct ForkState {
    /// Session id → metadata record mirror.
    metadata: BTreeMap<String, Value>,
    /// Sessions with a metadata fetch in flight.
    fetching: HashSet<String>,
    /// Credential id → display label, from the last accounts fetch.
    account_labels: BTreeMap<String, String>,
    dialog: Option<KeyDialog>,
}

struct KeyDialog {
    session: String,
    accounts: Vec<(String, String)>,
    loading: bool,
}

pub(crate) static FORK: Slot<ForkState> = Slot::new();

pub struct ForkFeature;

impl Feature<App> for ForkFeature {
    fn id(&self) -> &'static str {
        "feature.fork.omnimodal"
    }

    fn register(&self, builder: &mut KernelBuilder<App>) {
        builder.register_slot(&FORK);
        builder.register_overlay(
            OverlayRegistration::<App>::new(KEY_OVERLAY_ID)
                .with_is_open(|s| s.kernel.slots.try_untracked(&FORK).is_some_and(|f| f.dialog.is_some()))
                .with_render(crate::overlays::layer::DIALOG, |s, cx| {
                    let p = crate::palette::pal(s.dark(cx));
                    render_key_dialog(s, &p, cx)
                })
                .with_dismiss(|s, tx| close_key_dialog(s, tx)),
        );
    }
}

#[derive(Clone)]
struct Current {
    server: ServerKey,
    session: String,
}

fn current(s: &App) -> Option<Current> {
    match rune::Tracked::untracked(&s.route) {
        Route::Session { server, id } => Some(Current {
            server: server.clone(),
            session: id.clone(),
        }),
        _ => None,
    }
}

/// Whether the fork chips show (an existing session is open).
pub fn has_chips(s: &App) -> bool {
    current(s).is_some()
}

fn mirror<'a>(s: &'a App, session: &str) -> Option<&'a Value> {
    s.kernel.slots.try_get(&FORK).and_then(|f| f.metadata.get(session))
}

fn credential_label(s: &App, metadata: &Value) -> String {
    let id = metadata.get("credentialID").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return "Default".to_owned();
    }
    s.kernel
        .slots
        .try_get(&FORK)
        .and_then(|f| f.account_labels.get(id))
        .cloned()
        .unwrap_or_else(|| "Key".to_owned())
}

fn chip(p: &Pal, key: &'static str, help: String, glyph: &'static Icon, ink: rune::Color) -> El {
    el()
        .key(key)
        .role("button")
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .preserve_focus_on_press(true)
        .tab_index(-1)
        .focus_inset(p)
        .label(help.clone())
        .help(help)
        .hover(p.hover)
        .press(p.pressed)
        .child(icon(glyph, 16.0).color(ink))
}

/// The credential chip: shows the pinned account (or Default) and opens the key dialog.
pub fn key_chip(s: &App, p: &Pal) -> Option<El> {
    let cur = current(s)?;
    let label = mirror(s, &cur.session).map_or_else(|| "Default".to_owned(), |m| credential_label(s, m));
    Some(
        chip(p, "fork-key", format!("API key: {label}"), &KEY_ICON, p.icon_muted)
            .on_press(|s: &mut App, tx: &mut Tx| open_key_dialog(s, tx)),
    )
}

/// The media-conversion chip: toggles this chat's conversion override on press.
pub fn media_chip(s: &App, p: &Pal) -> Option<El> {
    let cur = current(s)?;
    let raw = mirror(s, &cur.session).is_some_and(|m| m.get("mediaConversion") == Some(&Value::Bool(false)));
    let (help, ink) = if raw {
        ("Media conversion: Raw".to_owned(), p.faint)
    } else {
        ("Media conversion: Convert".to_owned(), p.icon_muted)
    };
    Some(chip(p, "fork-media", help, &MEDIA_ICON, ink).on_press(|s: &mut App, tx: &mut Tx| toggle_media(s, tx)))
}

/// Session-event hook (from `session/events`): mirror metadata updates and lazily
/// fetch the current session's record on first sight.
pub fn on_event(s: &mut App, ty: &str, sid: &str, data: &Value) {
    if sid.is_empty() {
        return;
    }
    if ty == "session.metadata.updated" {
        if let Some(metadata) = data.get("metadata") {
            s.kernel.slots.get_mut(&FORK).metadata.insert(sid.to_owned(), metadata.clone());
        }
        return;
    }
    let Some(cur) = current(s) else { return };
    if cur.session == sid {
        ensure_fetch(s, cur);
    }
}

fn ensure_fetch(s: &mut App, cur: Current) {
    {
        let state = s.kernel.slots.get_mut(&FORK);
        if state.metadata.contains_key(&cur.session) || !state.fetching.insert(cur.session.clone()) {
            return;
        }
    }
    let session = cur.session.clone();
    spawn(s, cur.server, move |srv| {
        let session = session.clone();
        Box::pin(async move {
            let value = srv.session_metadata(&session).await.ok();
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                let state = s.kernel.slots.get_mut(&FORK);
                state.fetching.remove(&session);
                if let Some(value) = value {
                    state.metadata.insert(session, value);
                }
            }) as Apply
        })
    });
}

fn spawn<F, Fut>(s: &mut App, server: ServerKey, work: F)
where
    F: FnOnce(Server) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Apply> + Send + 'static,
{
    crate::servers::runtime::with_server_no_snap(s, &server, |s| {
        s.job_after_async(Duration::ZERO, move |srv| work(srv));
    });
}

fn toggle_media(s: &mut App, _tx: &mut Tx) {
    let Some(cur) = current(s) else { return };
    let session = cur.session.clone();
    spawn(s, cur.server, move |srv| {
        let session = session.clone();
        Box::pin(async move {
            let mut object = srv
                .session_metadata(&session)
                .await
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            if object.get("mediaConversion") == Some(&Value::Bool(false)) {
                object.remove("mediaConversion");
            } else {
                object.insert("mediaConversion".into(), Value::Bool(false));
            }
            let value = Value::Object(object);
            let written = srv.set_session_metadata(&session, value.clone()).await.is_ok();
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                if written {
                    s.kernel.slots.get_mut(&FORK).metadata.insert(session, value);
                }
            }) as Apply
        })
    });
}

fn session_dir(s: &App, session: &str) -> String {
    s.sessions
        .iter()
        .find(|info| info.id.as_str() == session)
        .map_or_else(String::new, |info| info.directory.as_str().to_owned())
}

fn open_key_dialog(s: &mut App, _tx: &mut Tx) {
    let Some(cur) = current(s) else { return };
    let provider = s.with_selection(|_, provider, _, _| provider.to_owned());
    {
        let state = s.kernel.slots.get_mut(&FORK);
        state.dialog = Some(KeyDialog {
            session: cur.session.clone(),
            accounts: Vec::new(),
            loading: true,
        });
    }
    ensure_fetch(s, cur.clone());
    let dir = session_dir(s, &cur.session);
    let session = cur.session.clone();
    spawn(s, cur.server, move |srv| {
        let session = session.clone();
        let provider = provider.clone();
        let dir = dir.clone();
        Box::pin(async move {
            let accounts = match srv.integrations(Some(&dir)).await {
                Ok(list) => list
                    .into_iter()
                    .find(|i| i.id == provider)
                    .map(|i| {
                        i.accounts()
                            .iter()
                            .map(|c| (c.id.clone(), label_of(c)))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
                Err(_) => Vec::new(),
            };
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                let state = s.kernel.slots.get_mut(&FORK);
                for (id, label) in &accounts {
                    state.account_labels.insert(id.clone(), label.clone());
                }
                if let Some(dialog) = state.dialog.as_mut()
                    && dialog.session == session
                {
                    dialog.accounts = accounts;
                    dialog.loading = false;
                }
            }) as Apply
        })
    });
}

fn label_of(connection: &opencode_kit::integration::Connection) -> String {
    let label = connection.label.trim();
    if label.is_empty() {
        "Key".to_owned()
    } else {
        label.to_owned()
    }
}

fn close_key_dialog(s: &mut App, _tx: &mut Tx) {
    s.kernel.slots.get_mut(&FORK).dialog = None;
}

fn select_key(s: &mut App, _tx: &mut Tx, credential: Option<String>) {
    let Some(cur) = current(s) else { return };
    s.kernel.slots.get_mut(&FORK).dialog = None;
    let session = cur.session.clone();
    spawn(s, cur.server, move |srv| {
        let session = session.clone();
        Box::pin(async move {
            let mut object = srv
                .session_metadata(&session)
                .await
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default();
            match &credential {
                Some(id) => {
                    object.insert("credentialID".into(), Value::String(id.clone()));
                }
                None => {
                    object.remove("credentialID");
                }
            }
            let value = Value::Object(object);
            let written = srv.set_session_metadata(&session, value.clone()).await.is_ok();
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                if written {
                    s.kernel.slots.get_mut(&FORK).metadata.insert(session, value);
                }
            }) as Apply
        })
    });
}

fn render_key_dialog(s: &App, p: &Pal, cx: &Cx<App>) -> Vec<El> {
    let Some(state) = s.kernel.slots.try_get(&FORK) else {
        return Vec::new();
    };
    let Some(dialog) = &state.dialog else {
        return Vec::new();
    };
    let pinned = mirror(s, &dialog.session)
        .and_then(|m| m.get("credentialID"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut rows = vec![key_row(p, "Default", pinned.is_empty(), None)];
    for (id, label) in &dialog.accounts {
        rows.push(key_row(p, label, pinned == id.as_str(), Some(id.clone())));
    }
    if dialog.loading {
        rows.push(text("…").key("fork-key-loading").color(p.muted));
    }
    let body = col()
        .key("fork-key-body")
        .gap(2.0)
        .padding(8.0)
        .children(rows);
    let card = widgets::dialog_card(p, DialogKind::Form)
        .key("fork-key-card")
        .child(text("API key").key("fork-key-title").color(p.text))
        .child(body);
    let win = widgets::dialog_window(cx, 1.0);
    widgets::sized_modal(
        KEY_OVERLAY_ID,
        p,
        DialogSize::Normal,
        Fit::Content,
        win,
        card,
    )
}

fn key_row(p: &Pal, label: &str, selected: bool, credential: Option<String>) -> El {
    let mark = if selected { "✓ " } else { "" };
    el()
        .key(format!("fork-key-row-{label}"))
        .role("button")
        .h(36.0)
        .padding(10.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .press(p.pressed)
        .on_press(move |s: &mut App, tx: &mut Tx| select_key(s, tx, credential.clone()))
        .child(text(format!("{mark}{label}")).color(p.text))
}

/// Persist an MCP server toggle into the global config (`disabled` flag) so it
/// survives restarts; the server-side update no-ops for servers not defined in
/// the global config. Called from the MCP host adapter on settled toggles.
pub fn persist_mcp(s: &mut App, server: &ServerKey, name: &str, enabled: bool) {
    let patch = json!({ "mcp": { "server": name, "enabled": enabled } });
    spawn(s, server.clone(), move |srv| {
        Box::pin(async move {
            let _ = srv.update_config_patch(patch).await;
            Box::new(|_: &mut App, _: &mut Tx| {}) as Apply
        })
    });
}
