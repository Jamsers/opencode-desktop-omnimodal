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
use rune::{Cx, El, Key, Tx, col, el, text};
use serde_json::{Value, json};

use crate::App;
use crate::jobs::Apply;
use crate::shell::nav::route::Route;

const KEY_OVERLAY_ID: &str = "fork.key-dialog";

#[derive(Default)]
pub struct ForkState {
    /// Session id → metadata record mirror.
    metadata: BTreeMap<String, Value>,
    /// Sessions with a metadata fetch in flight.
    fetching: HashSet<String>,
    /// Credential id → display label, from the last accounts fetch.
    account_labels: BTreeMap<String, String>,
    /// Provider id → its active credential id (the server lists it first).
    active_by_provider: BTreeMap<String, String>,
    dialog: Option<KeyDialog>,
}

struct KeyDialog {
    session: String,
    provider: String,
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
                .with_key(|s, ev, tx| {
                    if ev.key == Key::Escape {
                        close_key_dialog(s, tx);
                        true
                    } else {
                        false
                    }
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

fn mirror<'a>(s: &'a App, session: &str) -> Option<&'a Value> {
    s.kernel.slots.try_get(&FORK).and_then(|f| f.metadata.get(session))
}

/// The credential a chat effectively uses: its pin, else the provider's active
/// account (first as the server lists them). `None` until accounts are fetched
/// and nothing is pinned.
fn effective_id(s: &App, provider: &str, metadata: &Value) -> Option<String> {
    let pinned = metadata.get("credentialID").and_then(Value::as_str).unwrap_or("");
    if !pinned.is_empty() {
        return Some(pinned.to_owned());
    }
    s.kernel
        .slots
        .try_get(&FORK)
        .and_then(|f| f.active_by_provider.get(provider).cloned())
}

fn credential_label(s: &App, provider: &str, metadata: &Value) -> String {
    match effective_id(s, provider, metadata) {
        Some(id) => s
            .kernel
            .slots
            .try_get(&FORK)
            .and_then(|f| f.account_labels.get(&id))
            .cloned()
            .unwrap_or_else(|| "Default".to_owned()),
        None => "Default".to_owned(),
    }
}

fn chip(p: &Pal, key: &'static str, help: String, label: &str, ink: rune::Color) -> El {
    el()
        .key(key)
        .role("button")
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .center()
        .preserve_focus_on_press(true)
        .tab_index(-1)
        .focus_inset(p)
        .label(help.clone())
        .help(help)
        .hover(p.hover)
        .press(p.pressed)
        .child(text(label.to_owned()).color(ink).shrink().truncate_fade())
}

/// The credential chip's label: the effective account's name (pin, else the
/// provider's active key), or `Default` before accounts are known.
pub fn key_label(s: &App) -> Option<String> {
    let cur = current(s)?;
    let provider = s.with_selection(|_, provider, _, _| provider.to_owned());
    Some(match mirror(s, &cur.session) {
        Some(metadata) => credential_label(s, &provider, metadata),
        None => "Default".to_owned(),
    })
}

/// The media chip's label: the current conversion mode for this chat.
pub fn media_label(s: &App) -> Option<&'static str> {
    let cur = current(s)?;
    let raw = mirror(s, &cur.session).is_some_and(|m| m.get("mediaConversion") == Some(&Value::Bool(false)));
    Some(if raw { "Raw" } else { "Convert" })
}

/// The credential chip: shows the pinned account (or Default) and opens the key dialog.
pub fn key_chip(s: &App, p: &Pal) -> Option<El> {
    let label = key_label(s)?;
    Some(
        chip(p, "fork-key", format!("API key: {label}"), &label, p.muted)
            .on_press(|s: &mut App, tx: &mut Tx| open_key_dialog(s, tx)),
    )
}

/// The media-conversion chip: toggles this chat's conversion override on press.
pub fn media_chip(s: &App, p: &Pal) -> Option<El> {
    let label = media_label(s)?;
    let ink = if label == "Raw" { p.faint } else { p.muted };
    Some(
        chip(p, "fork-media", format!("Media conversion: {label}"), label, ink)
            .on_press(|s: &mut App, tx: &mut Tx| toggle_media(s, tx)),
    )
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
    let provider = s.with_selection(|_, provider, _, _| provider.to_owned());
    let dir = session_dir(s, &cur.session);
    spawn(s, cur.server, move |srv| {
        let session = session.clone();
        let provider = provider.clone();
        Box::pin(async move {
            let value = srv.session_metadata(&session).await.ok();
            let accounts = fetch_accounts(&srv, &dir, &provider).await;
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                let state = s.kernel.slots.get_mut(&FORK);
                state.fetching.remove(&session);
                if let Some(value) = value {
                    state.metadata.insert(session.clone(), value);
                }
                cache_accounts(state, &provider, &accounts);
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

/// The provider's stored accounts as `(credential id, label)`, active first.
async fn fetch_accounts(srv: &Server, dir: &str, provider: &str) -> Vec<(String, String)> {
    match srv.integrations(Some(dir)).await {
        Ok(list) => list
            .into_iter()
            .find(|i| i.id == provider)
            .map(|i| i.accounts().iter().map(|c| (c.id.clone(), label_of(c))).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn cache_accounts(state: &mut ForkState, provider: &str, accounts: &[(String, String)]) {
    for (id, label) in accounts {
        state.account_labels.insert(id.clone(), label.clone());
    }
    if let Some((active, _)) = accounts.first() {
        state.active_by_provider.insert(provider.to_owned(), active.clone());
    }
}

fn open_key_dialog(s: &mut App, _tx: &mut Tx) {
    let Some(cur) = current(s) else { return };
    let provider = s.with_selection(|_, provider, _, _| provider.to_owned());
    {
        let state = s.kernel.slots.get_mut(&FORK);
        state.dialog = Some(KeyDialog {
            session: cur.session.clone(),
            provider: provider.clone(),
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
            let accounts = fetch_accounts(&srv, &dir, &provider).await;
            Box::new(move |s: &mut App, _tx: &mut Tx| {
                let state = s.kernel.slots.get_mut(&FORK);
                cache_accounts(state, &provider, &accounts);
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
    // Selecting the provider's active account clears the pin (falls back to it);
    // selecting any other account pins it.
    let credential = {
        let state = s.kernel.slots.get_mut(&FORK);
        let active = state
            .dialog
            .as_ref()
            .and_then(|d| state.active_by_provider.get(&d.provider).cloned());
        state.dialog = None;
        match credential {
            Some(id) if Some(&id) == active.as_ref() => None,
            other => other,
        }
    };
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
    let empty = serde_json::json!({});
    let effective = effective_id(s, &dialog.provider, mirror(s, &dialog.session).unwrap_or(&empty));
    // Only real accounts are listed; the effective one (pin, else active) is
    // selected. With nothing saved, one inert Default row stands in.
    let mut rows: Vec<El> = if dialog.accounts.is_empty() && !dialog.loading {
        vec![key_row(p, "Default", true, None)]
    } else {
        dialog
            .accounts
            .iter()
            .map(|(id, label)| key_row(p, label, effective.as_deref() == Some(id.as_str()), Some(id.clone())))
            .collect()
    };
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
        .child(body)
        .modal_tx(true, |s: &mut App, tx: &mut Tx| {
            close_key_dialog(s, tx);
            tx.animated();
        });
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
