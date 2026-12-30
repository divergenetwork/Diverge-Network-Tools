//! `add_account`: a GitHub or a Google account, signed in by a
//! person, and kept.
//!
//! An account is signed in at its issuer's own page, by a device
//! code: the tool asks the issuer for a code, a person opens the page
//! and enters it, and the tool's poll is answered the account's
//! tokens. The tool has no page of its own to show the code on. It
//! puts a request, which carries the page and the code, to whoever
//! the caller names, and withdraws it once the sign-in has ended. The
//! request takes no answer: signing in at the issuer is the answer, so
//! nobody can end it before then by replying.

use std::time::Duration;

use diverge_sdk::civilization::endpoints::requests::create::client::execute::execute;
use diverge_sdk::civilization::endpoints::requests::create::client::request::{Frame as Request, Only, To};
use diverge_sdk::civilization::endpoints::requests::create::server::response::Frame as Answer;
use diverge_sdk::identity_diverge_network::{self, Error, Issuer};
use futures_util::StreamExt as _;
use rmcp::model::ContentBlock;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::civilization::{unauthorized, undecided};
use crate::state::Shared;

/// An issuer of accounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Named {
    /// GitHub.
    Github,
    /// Google.
    Google,
}

impl Named {
    /// The issuer's name, as the SDK's table of issuers has it.
    fn name(self) -> &'static str {
        match self {
            Named::Github => "github",
            Named::Google => "google",
        }
    }

    /// The issuer, as a person reads it.
    fn title(self) -> &'static str {
        match self {
            Named::Github => "GitHub",
            Named::Google => "Google",
        }
    }
}

/// `add_account`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Add {
    /// Where the account is: `github` or `google`.
    pub issuer: Named,
    /// Who is asked to sign in: any of accounts, agents and tools,
    /// each named or by tag, and more than one of each. The request goes to every one named. Absent,
    /// it goes to everyone.
    #[serde(default)]
    pub recipients: Option<Only>,
    /// How many seconds to wait for the sign-in. Absent, for as long
    /// as the issuer's code is good, which is also the most: about
    /// fifteen minutes at GitHub, thirty at Google.
    #[serde(default)]
    pub timeout_seconds: Option<u64>,
}

/// What the request says: where to go, and the code to enter there.
fn asked(issuer: Named, page: &str, with_code: Option<&str>, code: &str, minutes: u64) -> String {
    let link = match with_code {
        Some(with_code) => format!("Open {with_code} and confirm the code {code}. If the page asks for a code, it is at {page}."),
        None => format!("Open {page} and enter the code {code}."),
    };
    format!(
        "Please sign in to {title}, to add your {title} account to Identity-Diverge-Network.\n\n{link}\n\nThe code is good for {minutes} minutes. Signing in adds the {title} account you sign in with to this tool, which keeps its sign-in. There is nothing to answer here: this request is withdrawn once the sign-in has gone through.",
        title = issuer.title()
    )
}

/// What the tool does by the request, as a refusal of it says.
const ACT: &str = "ask anyone to sign in";

/// Why the request is made, for whoever authorizes it.
fn justification(issuer: Named) -> String {
    format!("To have a person sign in a {} account, for `add_account`.", issuer.title())
}

/// The request, made: read to the civilization's `created`. A request that
/// goes to nobody, or that the civilization does not let the tool make, is
/// the failure, and no sign-in is waited for.
async fn made(answers: &mut (impl futures_util::Stream<Item = Result<Answer, impl std::fmt::Display>> + Unpin)) -> Result<(), String> {
    loop {
        return match answers.next().await {
            Some(Ok(Answer::Created(_))) => Ok(()),
            Some(Ok(Answer::Responded(_))) => continue,
            Some(Ok(Answer::NoRecipient)) => Err("the request to sign in would go to nobody: none of the recipients named exists".to_string()),
            Some(Ok(Answer::Unauthorized)) => Err(unauthorized(ACT, None)),
            Some(Ok(Answer::UnauthorizedWithMessage(why))) => Err(unauthorized(ACT, Some(&why))),
            Some(Ok(Answer::UnauthorizedWithError(error))) => Err(undecided(ACT, error.0)),
            Some(Ok(Answer::Error(error))) => Err(error.0.to_string()),
            Some(Err(error)) => Err(format!("the request to sign in could not be made: {error}")),
            None => Err("the civilization ended the request to sign in before it was made".to_string()),
        };
    }
}

/// `add_account`: the account signed in, and kept.
///
/// The rules:
///
/// 1. **A code is asked of the issuer first.** No request is made for
///    a sign-in that cannot begin.
/// 2. **The request carries the page and the code**, and goes to the
///    recipients named, or to everyone. It is made before anything is
///    waited for: one that goes to nobody ends the call there.
/// 3. **What is waited for is the sign-in, not an answer.** The tool
///    polls the issuer until a person has entered the code. An answer
///    to the request ends the request, as any answer does, and the
///    sign-in is still waited for.
/// 4. **For `timeout_seconds`, and no longer than the code is good.**
/// 5. **The request is withdrawn when the wait ends**, however it
///    ends: signed in, denied, expired or timed out.
/// 6. **An account signed in is kept**, in place of what was kept of
///    it before. The answer is `account`, `issuer`, `id`, and
///    `username`, the account's at `identity.diverge.network`, null
///    where it has set none.
pub async fn add(state: &Shared, parameters: Add) -> Result<Value, String> {
    if parameters.timeout_seconds == Some(0) {
        return Err("`timeout_seconds` is how long to wait, and is at least 1".to_string());
    }
    let issuer: &'static Issuer = identity_diverge_network::issuer(parameters.issuer.name()).map_err(|error| error.to_string())?;
    let title = parameters.issuer.title();
    // Rule 1.
    let device = identity_diverge_network::begin(&state.http, issuer).await.map_err(|error| format!("{title} would not begin a sign-in: {error}"))?;
    // Rule 4.
    let seconds = parameters.timeout_seconds.map_or(device.expires_in, |asked| asked.min(device.expires_in));
    // Rule 2.
    let text = asked(parameters.issuer, &device.verification_uri, device.verification_uri_complete.as_deref(), &device.user_code, device.expires_in / 60);
    let request = Request { justification: Some(justification(parameters.issuer)), request: vec![ContentBlock::text(text)], to: parameters.recipients.map_or(To::All, To::Only), respondable: false, relay: None };
    let request = &request;
    let (mut answers, withdraw) = state.civilization.open(&state.client, "the request to sign in", |handle| async move { execute(&handle, request).await }).await?;
    made(&mut answers).await?;
    // Rule 3.
    let waited = async {
        let signing_in = device.wait(&state.http);
        tokio::pin!(signing_in);
        let timeout = tokio::time::sleep(Duration::from_secs(seconds));
        tokio::pin!(timeout);
        let mut open = true;
        loop {
            tokio::select! {
                signed_in = &mut signing_in => break signed_in.map_err(|error| match error {
                    Error::Denied => format!("the sign-in was denied at {title}"),
                    Error::Expired => format!("{title}'s code expired before anyone signed in"),
                    error => format!("the sign-in at {title} failed: {error}"),
                }),
                () = &mut timeout => break Err(format!("nobody signed in at {title} within {seconds} seconds")),
                // An answer, which ends the request and not the wait.
                answer = answers.next(), if open => open = matches!(answer, Some(Ok(Answer::Created(_)))),
            }
        }
    }
    .await;
    // Rule 5.
    let _ = withdraw.cancel().await;
    // Rule 6.
    let (id, tokens) = waited?;
    state.store.add(&state.client, issuer, &id, &tokens).await?;
    let username = state.store.learn(&state.client, &state.http, issuer, &id).await.ok().flatten();
    Ok(json!({ "account": format!("{}.{id}", issuer.name), "issuer": issuer.name, "id": id, "username": username }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_says_the_page_and_the_code() {
        let text = asked(Named::Github, "https://github.com/login/device", None, "ABCD-EFGH", 15);
        assert!(text.contains("Open https://github.com/login/device and enter the code ABCD-EFGH."), "{text}");
        assert!(text.contains("good for 15 minutes"), "{text}");
        let text = asked(Named::Google, "https://www.google.com/device", Some("https://www.google.com/device?user_code=ABCD"), "ABCD", 30);
        assert!(text.contains("Open https://www.google.com/device?user_code=ABCD and confirm the code ABCD."), "{text}");
    }

    #[tokio::test]
    async fn a_request_that_is_not_made_says_why() {
        let made = async |answer: Answer| made(&mut futures_util::stream::iter([Ok::<_, String>(answer)])).await;
        assert_eq!(made(Answer::Unauthorized).await, Err("this tool is not authorized to ask anyone to sign in".to_string()));
        assert_eq!(made(Answer::UnauthorizedWithMessage("ask me first".to_string())).await, Err("this tool is not authorized to ask anyone to sign in: ask me first".to_string()));
        assert!(made(Answer::UnauthorizedWithError(diverge_sdk::shared::error::Error(json!("no authorizer")))).await.expect_err("undecided").contains("could not be decided"));
        assert!(made(Answer::NoRecipient).await.expect_err("nobody").contains("would go to nobody"));
        assert_eq!(justification(Named::Github), "To have a person sign in a GitHub account, for `add_account`.");
    }

    #[test]
    fn the_parameters_are_read() {
        let add: Add = serde_json::from_value(json!({ "issuer": "github" })).expect("the issuer alone");
        assert_eq!(add.issuer, Named::Github);
        assert!(add.recipients.is_none() && add.timeout_seconds.is_none());
        let add: Add = serde_json::from_value(json!({
            "issuer": "google",
            "timeout_seconds": 120,
            "recipients": {
                "accounts": [{ "issuer": "https://identity.diverge.network", "subject": "ronald.admin" }, { "issuer": "https://identity.diverge.network", "subject": "ronald.other" }],
                "account_tags": ["oncall"],
                "agents": [{ "name": "helper" }],
                "tools": [{ "template": "77aa", "owner": "template" }],
            },
        }))
        .expect("every member");
        let recipients = add.recipients.expect("recipients");
        assert_eq!((recipients.accounts.len(), recipients.agents.len(), recipients.tools.len()), (2, 1, 1));
        assert!(serde_json::from_value::<Add>(json!({ "issuer": "gitlab" })).is_err());
        assert!(serde_json::from_value::<Add>(json!({ "issuer": "github", "recipients": { "everyone": true } })).is_err());
        // Every issuer named here is one the SDK has.
        for named in [Named::Github, Named::Google] {
            assert!(identity_diverge_network::issuer(named.name()).is_ok());
        }
    }
}
