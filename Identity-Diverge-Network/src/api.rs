//! The API, beneath `/api`: an account's token, for another program
//! that uses it.
//!
//! An account's token is what proves the account to
//! `identity.diverge.network` and to `registry.diverge.network`. A
//! tool that works for an account there, and is not this one, has it
//! from here: over its own connection to the civilization, which says who
//! is asking.
//!
//! The rules:
//!
//! 1. `GET /api/accounts/{account}/token` is the token of the account
//!    written `<issuer>.<id>`, as `list_accounts` names it.
//! 2. `GET /api/usernames/{username}/token` is the token of the
//!    account whose username that is: the namespace it owns at the
//!    registry.
//! 3. The answer is `account`, `issuer`, `username`, `token` and
//!    `expires`:
//!    - `token` is the one of the account's that
//!      `identity.diverge.network` and the registry take: GitHub's
//!      access token, Google's ID token. It is good now, renewed
//!      first where it had expired.
//!    - `expires` is when it stops being good, in seconds since 1970,
//!      or `null` for one that does not expire. A caller keeps the
//!      token until then, and asks again for the next.
//!    - `issuer` is what the token is presented with: `github` or
//!      `google`.
//! 4. Every request carries its caller, stamped by the civilization. One
//!    with none, and the public, is `403`: a token is never
//!    published.
//! 5. An account that is not kept is `404`; one signed out at its
//!    issuer is `409`; any other failure is `502`. Each is
//!    `{"error":…}`.
//! 6. No answer is to be kept by anything between: `Cache-Control:
//!    no-store`.
//! 7. `GET /api/accounts` is every account the tool keeps, as
//!    `accounts`, sorted by `account`: each with `account`, `issuer`,
//!    `id`, `username` and `added`, as `list_accounts` states one,
//!    and with no token. It is for a tool that lets its own caller
//!    choose an account to work as. Rule 4 holds of it too: the
//!    accounts are not published.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use diverge_sdk::identity_diverge_network;
use diverge_sdk::shared::mcp::attestation::Caller;
use serde_json::json;

use crate::page::Asked;
use crate::state::Shared;
use crate::store::{self, Refused};

/// The path of the accounts: rule 7.
pub const ACCOUNTS: &str = "/api/accounts";

/// The routes beneath `/api`.
pub fn routes(state: Shared) -> Router {
    Router::new().route(ACCOUNTS, get(accounts)).route("/api/accounts/{account}/token", get(of_account)).route("/api/usernames/{username}/token", get(of_username)).with_state(state)
}

/// Rule 5: a refusal, its status and why.
fn refused(status: StatusCode, why: impl Into<String>) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(json!({ "error": why.into() }))).into_response()
}

/// Rule 4: whether the request's caller is one a token is answered
/// to, or why not.
fn admitted(headers: &HeaderMap) -> Result<(), String> {
    let stamp = headers.get(diverge_sdk::shared::mcp::KEY).ok_or("the request carries no caller")?;
    let text = stamp.to_str().map_err(|error| error.to_string())?;
    match serde_json::from_str::<Caller>(text) {
        Ok(Caller::Public { .. }) => Err("the public is not served: a token is never published".to_string()),
        Ok(_) => Ok(()),
        Err(error) => Err(format!("the request's caller does not read: {error}")),
    }
}

/// Rule 3: the token of the account `id` at `issuer`, answered.
async fn answered(state: &Shared, issuer: &str, id: &str) -> Response {
    let Ok(issuer) = identity_diverge_network::issuer(issuer) else {
        return refused(StatusCode::NOT_FOUND, format!("no account {issuer}.{id} is kept"));
    };
    let granted = match state.store.granted(&state.client, &state.http, issuer, id, issuer.presents).await {
        Ok(granted) => granted,
        Err(why @ Refused::NotKept(_)) => return refused(StatusCode::NOT_FOUND, why.to_string()),
        Err(why @ Refused::SignedOut(_)) => return refused(StatusCode::CONFLICT, why.to_string()),
        Err(why @ Refused::Failed(_)) => return refused(StatusCode::BAD_GATEWAY, why.to_string()),
    };
    // The username, as it is kept: null where the account has none.
    let username = state.store.username(&state.client, &state.http, issuer, id).await.ok().flatten();
    let body = json!({ "account": format!("{}.{id}", issuer.name), "issuer": issuer.name, "username": username, "token": granted.token, "expires": granted.expires });
    ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

/// Rule 7.
async fn accounts(State(state): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(why) = admitted(&headers) {
        return refused(StatusCode::FORBIDDEN, why);
    }
    // Every account, as one page: a caller that pages does so itself.
    let all = Asked { after: None, before: None, count: Some(u64::MAX) };
    match state.store.list(&state.client, &state.http, all).await {
        Ok((accounts, _, _)) => ([(header::CACHE_CONTROL, "no-store")], Json(json!({ "accounts": accounts }))).into_response(),
        Err(why) => refused(StatusCode::BAD_GATEWAY, why),
    }
}

/// Rule 1.
async fn of_account(State(state): State<Shared>, headers: HeaderMap, Path(account): Path<String>) -> Response {
    if let Err(why) = admitted(&headers) {
        return refused(StatusCode::FORBIDDEN, why);
    }
    match store::named(&account) {
        Ok((issuer, id)) => answered(&state, issuer, id).await,
        Err(why) => refused(StatusCode::NOT_FOUND, why),
    }
}

/// Rule 2.
async fn of_username(State(state): State<Shared>, headers: HeaderMap, Path(username): Path<String>) -> Response {
    if let Err(why) = admitted(&headers) {
        return refused(StatusCode::FORBIDDEN, why);
    }
    match state.store.named(&state.client, &state.http, &username).await {
        Ok(Some((issuer, id))) => answered(&state, &issuer, &id).await,
        Ok(None) => refused(StatusCode::NOT_FOUND, format!("no account kept has the username {username}")),
        Err(why) => refused(StatusCode::BAD_GATEWAY, why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Headers stamped with `caller`, as the civilization stamps a request.
    fn stamped(caller: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(diverge_sdk::shared::mcp::KEY, caller.parse().expect("a header's value"));
        headers
    }

    #[test]
    fn a_token_is_answered_to_a_caller_the_civilization_names_and_never_to_the_public() {
        assert!(admitted(&HeaderMap::new()).is_err());
        assert!(admitted(&stamped("not json")).is_err());
        assert!(admitted(&stamped(r#"{"kind":"client","identity":{"issuer":"https://identity.diverge.network","subject":"ronald.admin"},"scope":"x"}"#)).is_ok());
        let public = serde_json::to_string(&serde_json::json!({ "kind": "public" })).expect("JSON");
        // Whatever the public's stamp carries beside its kind, it is refused.
        assert!(admitted(&stamped(&public)).is_err());
    }
}
