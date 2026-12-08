//! `POST /register`: the registration, once, and what the tool asks of
//! the daemon.

use std::sync::OnceLock;

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::shared::permission::{Grant, Reach, dependency_tools, images};
use serde_json::{Value, json};

use crate::arguments::Arguments;

/// The one registration.
static REGISTERED: OnceLock<Request> = OnceLock::new();

/// What the tool asks of the daemon, and nothing else:
///
/// 1. **To use the identity tool's API**, and no other tool's: that is
///    where it has an account's credential from. See
///    [`auth`](crate::auth).
/// 2. **To publish images**, from whichever provider the daemon picks
///    or the caller names, which is what `publish_image` does.
///
/// Everything else it does is asked of the registry itself.
fn permissions() -> Vec<Grant> {
    let identity = dependency_tools::Key { template: crate::auth::identity_id().to_string(), owner: dependency_tools::Owner::Template };
    vec![
        Grant::DependencyTools(dependency_tools::Permission::Over { actions: vec![dependency_tools::Over::Api], within: dependency_tools::Within::Tools(vec![identity]) }),
        Grant::Images(images::Permission::Over { actions: vec![images::Action::Publish], within: Reach::Any }),
    ]
}

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`] are `400`, with why.
/// 2. A second registration is `409`, whatever it carries.
/// 3. Otherwise `200`, with [`permissions`]. A tool declares no
///    dependencies.
pub async fn register(Json(request): Json<Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    serde_json::from_value::<Arguments>(request.arguments.clone()).map_err(|error| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error.to_string() }))))?;
    if REGISTERED.set(request).is_err() {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "already registered, and it never changes" }))));
    }
    Ok((StatusCode::OK, Json(Response { dependencies: Vec::new(), permissions: permissions() })))
}
