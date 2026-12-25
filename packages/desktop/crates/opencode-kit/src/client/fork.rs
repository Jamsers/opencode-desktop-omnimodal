//! FORK (omnimodal): session-metadata and config-patch client calls for the
//! per-session credential pin, media-conversion override, and persistent MCP
//! toggles. Split out of `client.rs` to respect the 800-line arch ceiling.

use serde_json::Value;

use super::Server;
use crate::client::WireError;

impl Server {
    /// FORK (omnimodal): the session's opaque metadata record (`session.get`), which
    /// packed SessionInfo rows do not retain. Per-session fork overrides
    /// (credential pin, media conversion) live here; `{}` when unset.
    pub async fn session_metadata(&self, session: &str) -> Result<Value, WireError> {
        let v = self.read(&format!("/api/session/{session}")).await?;
        Ok(v.get("data")
            .unwrap_or(&v)
            .get("metadata")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({})))
    }

    /// FORK (omnimodal): replace the session's metadata record (`session.update`).
    /// Callers read-modify-write via [`Self::session_metadata`]; the server replaces
    /// the whole record, so dropping a key here clears that override.
    pub async fn set_session_metadata(
        &self,
        session: &str,
        metadata: Value,
    ) -> Result<(), WireError> {
        self.write(
            "PATCH",
            &format!("/api/session/{session}"),
            Some(serde_json::json!({ "metadata": metadata })),
        )
        .await
        .map(|_| ())
    }

    /// FORK (omnimodal): patch global config (`experimental.config.update`) with the
    /// fork's `Config.Patch` shape (MCP server enabled flags).
    pub async fn update_config_patch(&self, patch: Value) -> Result<(), WireError> {
        self.write("PATCH", "/api/experimental/config", Some(patch))
            .await
            .map(|_| ())
    }
}
