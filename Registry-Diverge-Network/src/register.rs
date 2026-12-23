//! `POST /register`: the registration, once, and what the tool asks of
//! the civilization.

use std::sync::OnceLock;

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::shared::permission::{Grant, Reach, images, tools};
use serde_json::{Value, json};

use crate::arguments::Arguments;

/// The one registration.
static REGISTERED: OnceLock<Request> = OnceLock::new();

/// What the tool asks of the civilization, and nothing else:
///
/// 1. **To use the API of the identity tool of its own namespace**,
///    and no other tool's: that is where it has an account's
///    credential from. An identity tool of another namespace is
///    another tool, which this one neither asks for nor reaches. See
///    [`auth`](crate::auth).
/// 2. **To publish images**, from whichever provider the civilization picks
///    or the caller names, which is what `publish_image` does.
///
/// Everything else it does is asked of the registry itself.
fn permissions(arguments: &Arguments) -> Vec<Grant> {
    let identity = tools::Key { template: crate::auth::asks(&arguments.namespace).to_string(), owner: tools::Owner::Template };
    vec![
        Grant::Tools(tools::Permission::Over { actions: vec![tools::Over::Api], within: tools::Within::Tools(vec![identity]) }),
        Grant::Images(images::Permission::Over { actions: vec![images::Action::Publish], within: Reach::Any }),
    ]
}

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`] are `400`, with why.
/// 2. A second registration is `409`, whatever it carries.
/// 3. Otherwise `200`, with [`permissions`]. A tool declares no
///    tools.
pub async fn register(Json(request): Json<Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    let arguments = serde_json::from_value::<Arguments>(request.arguments.clone()).map_err(|error| error.to_string()).and_then(|arguments| arguments.refused().map_or(Ok(arguments), Err)).map_err(|error| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error }))))?;
    if REGISTERED.set(request).is_err() {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "already registered, and it never changes" }))));
    }
    Ok((StatusCode::OK, Json(Response { dependencies: Vec::new(), permissions: permissions(&arguments) })))
}
