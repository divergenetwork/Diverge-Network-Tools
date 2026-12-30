//! `add_identity`: a subject of `identity.diverge.network`, signed in
//! on the civilization's host, as one of the tool's accounts.
//!
//! An identity there is `<username>.<name>`: the username of the
//! account that owns it, and a name the owner chooses. It is signed in
//! by a device code, as an account is, with one difference: the one
//! who approves the code is the account, and the tool holds the
//! account. So nobody is asked anything: the civilization begins the login
//! on its host, and the tool approves it.

use diverge_sdk::civilization::endpoints::identities::login::client::execute::execute;
use diverge_sdk::civilization::endpoints::identities::login::client::request::Frame as Request;
use diverge_sdk::civilization::endpoints::identities::login::server::response::Frame as Answer;
use diverge_sdk::identity_diverge_network::{self, CLIENT_ID, ISSUER, SERVICE};
use futures_util::StreamExt as _;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::civilization::{unauthorized, undecided};
use crate::state::Shared;
use crate::store;

/// `add_identity`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Add {
    /// The account the identity is of, as `list_accounts` names it:
    /// `<issuer>.<id>`, as `github.12345` is. It has a username, which
    /// is the first part of the identity's subject.
    pub account: String,
    /// The identity's name: the second part of its subject, 1 to 64
    /// of `a-z`, `0-9`, `-` and `_`. The whole subject is
    /// `<username>.<name>`. A name never used before begins a new
    /// identity; one used before signs the same identity in again.
    pub name: String,
}

/// Whether `name` may be an identity's: what `identity.diverge.network`
/// takes, checked here so that nothing is begun for one it would
/// refuse.
pub fn named(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_')
}

/// What the tool does by the login, as a refusal of it says.
const ACT: &str = "sign an identity in on the civilization's host";

/// Why the login is begun, for whoever authorizes it.
fn justification(subject: &str) -> String {
    format!("To sign in the identity `{subject}` on the civilization's host, for `add_identity`.")
}

/// `add_identity`: the identity, signed in on the civilization's host.
///
/// The rules:
///
/// 1. **The account is one the tool keeps, and has a username.** One
///    that has set none owns no identity, and nothing is begun.
/// 2. **Its token is had first**, good now, renewed where it has
///    expired. An account that cannot approve begins no login.
/// 3. **The civilization begins the login**, on its own host: its
///    `identities login`, of the whole subject. The civilization asks
///    `identity.diverge.network` for the code and polls it.
/// 4. **The tool approves the code** the civilization answers, as the
///    account, for the name. The code is one this call began a moment
///    before, and no other is ever approved.
/// 5. **Waited for.** The answer is the civilization's: the identity, its
///    `issuer` and its `subject`, now on the civilization's host. Any other
///    ending is the failure, and nothing is signed in. A failure drops
///    the civilization's answers, which ends the login there.
pub async fn add(state: &Shared, parameters: Add) -> Result<Value, String> {
    if !named(&parameters.name) {
        return Err(format!("`name` is 1 to 64 of `a-z`, `0-9`, `-` and `_`, and {:?} is not", parameters.name));
    }
    // Rule 1.
    let (issuer, id) = store::named(&parameters.account)?;
    let issuer = identity_diverge_network::issuer(issuer).map_err(|error| error.to_string())?;
    let username = state.store.username(&state.client, &state.http, issuer, id).await?.ok_or_else(|| {
        format!("the account {} has set no username at identity.diverge.network, and so owns no identity: `set_account_username` sets one, once and for good", parameters.account)
    })?;
    let subject = format!("{username}.{}", parameters.name);
    // Rule 2.
    let token = state.store.token(&state.client, &state.http, issuer, id, issuer.presents).await?;
    // Rule 3.
    let request = Request { justification: Some(justification(&subject)), issuer: ISSUER.to_string(), subject: subject.clone(), client_id: CLIENT_ID.to_string(), scope: None, resource: None, relay: None };
    let request = &request;
    let (mut answers, _login) = state.civilization.open(&state.client, "the login", |handle| async move { execute(&handle, request).await }).await?;
    // Rules 4 and 5.
    loop {
        let why = match answers.next().await {
            Some(Ok(Answer::Pending(pending))) => {
                identity_diverge_network::approve(&state.http, SERVICE, issuer, &token, &pending.user_code, &parameters.name).await.map_err(|error| format!("identity.diverge.network would not approve the login of {subject}: {error}"))?;
                continue;
            }
            Some(Ok(Answer::SignedIn(identity))) => return Ok(json!({ "issuer": identity.issuer, "subject": identity.subject })),
            Some(Ok(Answer::Held)) => "another login of it is in progress on the civilization's host".to_string(),
            Some(Ok(Answer::Unauthorized)) => unauthorized(ACT, None),
            Some(Ok(Answer::UnauthorizedWithMessage(why))) => unauthorized(ACT, Some(&why)),
            Some(Ok(Answer::UnauthorizedWithError(error))) => undecided(ACT, error.0),
            Some(Ok(Answer::Denied)) => "the login was denied".to_string(),
            Some(Ok(Answer::Expired)) => "the login's code expired before it was approved".to_string(),
            Some(Ok(Answer::OtherSubject(identity))) => format!("the login signed in {}, which is another identity", identity.subject),
            Some(Ok(Answer::Error(error))) => error.0.to_string(),
            Some(Err(error)) => error.to_string(),
            None => "the civilization ended the login before saying how it ended".to_string(),
        };
        return Err(format!("{subject} was not signed in: {why}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_name_may_be() {
        for name in ["civilization", "civilization-a", "provider_2", "a", &"a".repeat(64)] {
            assert!(named(name), "{name}");
        }
        for name in ["", "Civilization", "my civilization", "ronald.civilization", &"a".repeat(65)] {
            assert!(!named(name), "{name}");
        }
    }

    #[test]
    fn a_login_says_which_identity_it_is_of() {
        assert_eq!(justification("ronald.civilization-b"), "To sign in the identity `ronald.civilization-b` on the civilization's host, for `add_identity`.");
    }

    #[test]
    fn the_parameters_are_read() {
        let add: Add = serde_json::from_value(json!({ "account": "github.12345", "name": "civilization-b" })).expect("both members");
        assert_eq!((add.account.as_str(), add.name.as_str()), ("github.12345", "civilization-b"));
        assert!(serde_json::from_value::<Add>(json!({ "account": "github.12345" })).is_err());
        assert!(serde_json::from_value::<Add>(json!({ "account": "github.12345", "name": "a", "subject": "ronald.a" })).is_err());
    }
}
