//! What every tool call shares.

use std::sync::Arc;

use diverge_sdk::container_proxy::inside::Client;

use crate::auth::Kept;
use crate::civilization::Civilization;

/// The container's own: its client of the proxy beside it, and its
/// client of the registry.
#[derive(Default)]
pub struct State {
    /// The proxy, as one client: the way to the civilization.
    pub client: Client,
    /// HTTP, to `registry.diverge.network`.
    pub http: reqwest::Client,
    /// The connection to the civilization, kept.
    pub civilization: Civilization,
    /// The credentials had of the identity tool, each kept a moment.
    pub credentials: Kept,
}

/// The state, shared.
pub type Shared = Arc<State>;
