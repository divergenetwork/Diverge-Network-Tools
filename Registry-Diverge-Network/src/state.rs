//! What every tool call shares.

use std::sync::Arc;

use diverge_sdk::container_proxy::inside::Client;

/// The container's own: its client of the proxy beside it, and its
/// client of the registry.
#[derive(Default)]
pub struct State {
    /// The proxy, as one client: the daemon.
    pub client: Client,
    /// HTTP, to `registry.diverge.network`.
    pub http: reqwest::Client,
}

/// The state, shared.
pub type Shared = Arc<State>;
