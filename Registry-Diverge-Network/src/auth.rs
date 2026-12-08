//! Whose credential a request to the registry carries, and where the
//! tool has it from.
//!
//! The registry takes an account's own token, the GitHub or Google
//! sign-in that `identity.diverge.network` knows it by. This tool
//! keeps no account. The identity tool does, and answers a token for
//! one over its API, which this tool reaches through the daemon, as
//! itself.
//!
//! The rules:
//!
//! 1. **An account is named two ways**: by its username, as `ronald`
//!    is, which is the namespace it owns at the registry; or as the
//!    identity tool's `list_accounts` names it, `<issuer>.<id>`, as
//!    `github.12345` is. A username has no period, so the two are
//!    told apart by one.
//! 2. **The identity tool is a dependency tool, shared**: one for
//!    every agent that declares it. It is named by its dependency
//!    template's id, which is the hash of [`identity`], the template
//!    itself. So an agent declares exactly that template, or this
//!    tool finds no identity tool: the same image, nothing beyond
//!    what the image needs, and no arguments.
//! 3. **A credential is kept for a minute at most**, and never past
//!    the token's own expiry. An account the identity tool has since
//!    forgotten stops working here within that minute; a token it
//!    renewed is asked for again when the one kept runs out.
//! 4. **Nothing of a credential is ever answered** to a caller, or
//!    written anywhere.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use diverge_sdk::daemon::endpoints::dependency_tools::api::client::execute::execute;
use diverge_sdk::daemon::endpoints::dependency_tools::api::client::request::Frame as Request;
use diverge_sdk::daemon::endpoints::dependency_tools::api::server::response::Frame as Answer;
use diverge_sdk::daemon::reference::{Dependency, Owner};
use diverge_sdk::shared::canonical;
use diverge_sdk::shared::containers::api::request::Head;
use diverge_sdk::shared::containers::dependencies::Template;
use diverge_sdk::shared::containers::request::{Image, Reference};
use futures_util::StreamExt as _;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use tokio::sync::Mutex;

use crate::state::Shared;

/// The identity tool's image: Identity-Diverge-Network 1.0.1, by its
/// digest. A release of the identity tool this tool is to ask is a
/// new digest here, and a release of this tool.
pub const IDENTITY_DIGEST: &str = "sha256:0aab7a592838319cf0137439b4aa45bfda7f3d7e166a20d85c03a3f4a2bd3ae5";

/// Where the identity tool's image is fetched from. It is no part of
/// the template's id: a reference says where the bytes are, not what
/// the tool is.
pub const IDENTITY_REPOSITORY: &str = "diverge/identity-diverge-network";

/// The identity tool of `namespace`, as an agent declares it: its
/// dependency template. The image, nothing beyond what the image says
/// it needs, and the namespace, which is the one argument the identity
/// tool takes.
pub fn identity(namespace: &str) -> Template {
    Template {
        image: Image { digest: IDENTITY_DIGEST.to_string(), references: vec![Reference { registry: crate::registry::HOST.to_string(), name: IDENTITY_REPOSITORY.to_string() }] },
        extra_memory: 0,
        extra_disk: 0,
        arguments: serde_json::json!({ "namespace": namespace }),
        provider: None,
        fuse_file_mounts: Vec::new(),
        fuse_directory_mounts: Vec::new(),
        agent_fuse_file_mounts: Vec::new(),
        agent_fuse_directory_mounts: Vec::new(),
        expose: Vec::new(),
    }
}

/// The identity tool of `namespace`, as the daemon names it: the id
/// of [`identity`], which is the lowercase hexadecimal SHA-256 of the
/// template's canonical bytes, its image's references left out.
/// Computed as the daemon computes it.
pub fn identity_id_of(namespace: &str) -> String {
    // A template of strings and numbers always serializes.
    let bytes = canonical::bytes(&identity(namespace).hashed()).unwrap_or_default();
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The identity tool this tool asks: the one of the namespace it was
/// made with, by its id. Kept at registration, and the same from then
/// on.
static IDENTITY: OnceLock<String> = OnceLock::new();

/// Keep the identity tool of `namespace` as the one this tool asks,
/// and answer its id. Called once, at registration.
pub fn asks(namespace: &str) -> &'static str {
    IDENTITY.get_or_init(|| identity_id_of(namespace))
}

/// The id of the identity tool this tool asks, once it is registered.
fn identity_id() -> Result<&'static str, String> {
    IDENTITY.get().map(String::as_str).ok_or_else(|| "the tool is not registered yet, so it has no identity tool to ask".to_string())
}

/// How long a credential is kept, at most, in seconds: rule 3.
const KEPT: i64 = 60;

/// How long before its expiry a token is no longer used, in seconds:
/// one that would end while the request it is for is on its way.
const EARLY: i64 = 30;

/// An account's credential at the registry.
#[derive(Clone, Deserialize)]
pub struct Credential {
    /// The account's issuer, by name: `github` or `google`.
    pub issuer: String,
    /// The token of that issuer's the registry takes.
    pub token: String,
    /// When the token expires, in seconds since 1970, where it does.
    #[serde(default)]
    pub expires: Option<i64>,
}

impl Credential {
    /// The credential, as a request's `Authorization` carries it.
    pub fn bearer(&self) -> String {
        format!("Bearer {}:{}", self.issuer, self.token)
    }
}

/// The credentials kept, each by the account it was asked for as, with
/// the second it is kept until.
#[derive(Default)]
pub struct Kept {
    credentials: Mutex<HashMap<String, (Credential, i64)>>,
}

/// Now, in seconds since the Unix epoch.
fn now() -> i64 {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

/// The second a credential had at `now` is kept until: rule 3.
fn until(credential: &Credential, now: i64) -> i64 {
    let kept = now + KEPT;
    credential.expires.map_or(kept, |expires| kept.min(expires - EARLY))
}

/// The path of the identity tool's API that answers the token of
/// `account`: rule 1. `None` for what names no account.
fn path(account: &str) -> Option<String> {
    let safe = |part: &str| !part.is_empty() && part.len() <= 128 && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if !safe(account) {
        return None;
    }
    Some(if account.contains('.') { format!("/api/accounts/{account}/token") } else { format!("/api/usernames/{account}/token") })
}

/// The credential of `account`, good now.
pub async fn of(state: &Shared, account: &str) -> Result<Credential, String> {
    let path = path(account).ok_or_else(|| format!("`account` is an account's username, or the account as the identity tool names it, `<issuer>.<id>`, and {account:?} is neither"))?;
    // Rule 3: the one kept, while it is.
    let now = now();
    if let Some((credential, until)) = state.credentials.credentials.lock().await.get(account)
        && *until > now
    {
        return Ok(credential.clone());
    }
    let credential = asked(state, account, path).await?;
    let until = until(&credential, now);
    let mut kept = state.credentials.credentials.lock().await;
    kept.retain(|_, (_, until)| *until > now);
    kept.insert(account.to_string(), (credential.clone(), until));
    Ok(credential)
}

/// The credential of `account`, asked of the identity tool: one
/// request to its API, through the daemon.
async fn asked(state: &Shared, account: &str, path: String) -> Result<Credential, String> {
    // Rule 2.
    let request = &Request { dependency: Dependency { template: identity_id()?.to_string(), owner: Owner::Template }, head: Head { method: "GET".to_string(), path, headers: Vec::new() }, relay: None };
    let (mut answers, api) = state.daemon.open(&state.client, "the identity tool", |handle| async move { execute(&handle, request).await }).await?;
    // The request has no body.
    api.end().await.map_err(|error| format!("the identity tool could not be asked: {error}"))?;
    let (mut status, mut body) = (None, Vec::new());
    while let Some(answer) = answers.next().await {
        match answer.map_err(|error| format!("the identity tool's answer did not arrive: {error}"))? {
            Answer::Head(head) => status = Some(head.status),
            Answer::Body(bytes) => body.extend_from_slice(&bytes),
            Answer::NotFound => return Err(format!("the daemon has no identity tool to ask for the credential of the account {account}: an agent declares it as a dependency, exactly as this tool's document says, and none has")),
            Answer::Forbidden => return Err("the daemon does not let this tool use the identity tool's API".to_string()),
            Answer::NoApi => return Err("the tool the daemon has under the identity tool's template serves no API".to_string()),
            Answer::Error(error) => return Err(format!("the identity tool could not be asked: {}", error.0)),
        }
    }
    match status {
        Some(200) => serde_json::from_slice(&body).map_err(|error| format!("the identity tool answered a token that does not read: {error}")),
        Some(status) => {
            let why = serde_json::from_slice::<serde_json::Value>(&body).ok().and_then(|body| body.get("error").and_then(serde_json::Value::as_str).map(str::to_string)).unwrap_or_else(|| String::from_utf8_lossy(&body).into_owned());
            Err(format!("the identity tool has no credential for the account {account} ({status}): {why}"))
        }
        None => Err("the identity tool answered nothing".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_is_named_by_its_username_or_as_the_identity_tool_names_it() {
        assert_eq!(path("ronald").as_deref(), Some("/api/usernames/ronald/token"));
        assert_eq!(path("my-org_2").as_deref(), Some("/api/usernames/my-org_2/token"));
        assert_eq!(path("github.12345").as_deref(), Some("/api/accounts/github.12345/token"));
        for account in ["", "a/b", "a b", "ronald?x", "../x"] {
            assert_eq!(path(account), None, "{account}");
        }
    }

    #[test]
    fn a_credential_is_kept_a_minute_and_never_past_its_expiry() {
        let credential = |expires| Credential { issuer: "github".to_string(), token: "t".to_string(), expires };
        assert_eq!(until(&credential(None), 1000), 1000 + KEPT);
        assert_eq!(until(&credential(Some(5000)), 1000), 1000 + KEPT);
        assert_eq!(until(&credential(Some(1040)), 1000), 1040 - EARLY);
        // One with no life left is kept for none.
        assert!(until(&credential(Some(1010)), 1000) <= 1000);
    }

    #[test]
    fn the_identity_tool_is_named_as_the_daemon_names_it() {
        // The template, as it is hashed: no reference, and no member that is absent.
        let hashed = String::from_utf8(canonical::bytes(&identity("my-team").hashed()).expect("the template serializes")).expect("JSON is text");
        assert_eq!(hashed, format!(r#"{{"arguments":{{"namespace":"my-team"}},"extra_disk":0,"extra_memory":0,"image":{{"digest":"{IDENTITY_DIGEST}"}}}}"#));
        // Its id: sixty-four lowercase hexadecimal characters, the same every time.
        let id = identity_id_of("my-team");
        assert!(id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)), "{id}");
        assert_eq!(id, identity_id_of("my-team"));
        // And it is this one, for the namespace `my-team`. A change to
        // the template is a change to this line, made knowingly: an
        // agent's declaration must change with it.
        assert_eq!(id, "f49a0e15b75f104735f30096aba240373d0c96cbaa263fcdbccad475ad60c69b");
        // Another namespace is another tool.
        assert_ne!(id, identity_id_of("other-team"));
        // The reference is where the image is fetched, and changes no id.
        assert_eq!(identity("my-team").image.references.len(), 1);
    }

    #[test]
    fn a_credential_is_presented_with_its_issuer() {
        let credential: Credential = serde_json::from_str(r#"{"account":"github.12345","issuer":"github","username":"ronald","token":"gho_x","expires":null}"#).expect("the identity tool's answer");
        assert_eq!(credential.bearer(), "Bearer github:gho_x");
        assert_eq!(credential.expires, None);
    }
}
