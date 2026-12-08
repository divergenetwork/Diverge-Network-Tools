//! `POST /register`: the registration, once, and what the tool asks of
//! the daemon.

use std::sync::OnceLock;

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::shared::permission::{Grant, Reach, accounts, agents, dependency_tools, identities, standalone_tools};
use serde_json::{Value, json};

use crate::arguments::Arguments;

/// The one registration.
static REGISTERED: OnceLock<Request> = OnceLock::new();

/// What the tool asks of the daemon, and nothing else:
///
/// 1. **To put a request to anyone.** An account is signed in by a
///    person, at its issuer's own page. The tool asks for that by a
///    request, which gives the page and the code, to whoever the
///    caller names: an account, an agent, a standalone tool or a
///    dependency tool, or all of them. Each of the four kinds has its
///    own grant.
/// 2. **To sign an identity in on the daemon's host.** Two grants: the
///    login that makes, of an identity that is not on the host yet,
///    and the login that replaces, of one that is.
/// 3. **To list the identities on the daemon's host**, so that
///    `list_identities` can say which of an account's are there.
fn permissions() -> Vec<Grant> {
    vec![
        Grant::Identities(identities::Permission::Make(vec![identities::Make::Login])),
        Grant::Identities(identities::Permission::Over { actions: vec![identities::Over::Login, identities::Over::List], within: Reach::Any }),
        Grant::Accounts(accounts::Permission::Over { actions: vec![accounts::Over::Request], within: Reach::Any }),
        Grant::Agents(agents::Permission::Over { actions: vec![agents::Over::Request], within: agents::Within::Any }),
        Grant::StandaloneTools(standalone_tools::Permission::Over { actions: vec![standalone_tools::Over::Request], within: standalone_tools::Within::Any }),
        Grant::DependencyTools(dependency_tools::Permission::Over { actions: vec![dependency_tools::Over::Request], within: dependency_tools::Within::Any }),
    ]
}

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`] are `400`, with why: this
///    is the only check of them there is, and what it says is what a
///    person reads as the tool's start error.
/// 2. A second registration is `409`, whatever it carries.
/// 3. Otherwise `200`, with [`permissions`]. A tool declares no
///    dependencies.
///
/// Nothing of the proxy's is touched here: the database and the
/// daemon are reached on first use.
pub async fn register(Json(request): Json<Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    // Rule 1.
    serde_json::from_value::<Arguments>(request.arguments.clone()).map_err(|error| error.to_string()).and_then(|arguments| arguments.refused().map_or(Ok(arguments), Err)).map_err(|error| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error }))))?;
    // Rule 2.
    if REGISTERED.set(request).is_err() {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "already registered, and it never changes" }))));
    }
    // Rule 3.
    Ok((StatusCode::OK, Json(Response { dependencies: Vec::new(), permissions: permissions() })))
}
