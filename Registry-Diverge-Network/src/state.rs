//! What every tool call shares.

use std::sync::Arc;

use diverge_sdk::container_proxy::inside::Client;
use tokio::sync::OnceCell;

use crate::arguments::Arguments;
use crate::auth::Kept;
use crate::civilization::Civilization;

/// The container's own: its client of the proxy beside it, and its
/// client of the registry.
#[derive(Default)]
pub struct State {
    /// What the tool was made with, once it is registered.
    pub arguments: OnceCell<Arguments>,
    /// The proxy, as one client: the way to the civilization.
    pub client: Client,
    /// HTTP, to `registry.diverge.network`.
    pub http: reqwest::Client,
    /// The connection to the civilization, kept.
    pub civilization: Civilization,
    /// The credentials had of the identity tool, each kept a moment.
    pub credentials: Kept,
}

impl State {
    /// The identity tool whose accounts this tool acts as, by its tool
    /// template's id. `None` where it was made with none, and acts as
    /// no account.
    pub fn identity(&self) -> Option<&str> {
        self.arguments.get()?.identity_diverge_network.as_deref()
    }
}

/// The state, shared.
pub type Shared = Arc<State>;
