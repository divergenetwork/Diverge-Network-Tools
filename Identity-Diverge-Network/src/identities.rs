//! `list_identities`, `list_refresh_tokens` and `delete_refresh_token`:
//! what an account owns at `identity.diverge.network`, read and ended.
//!
//! An identity there is a subject, `<username>.<name>`, and it is
//! there while it is signed in somewhere: each sign-in is one refresh
//! token, and an identity with none is gone until it is signed in
//! again. So what an account owns is listed as its subjects, and each
//! subject as its refresh tokens. No token itself is ever answered:
//! `identity.diverge.network` answers none.
//!
//! Every ask here is made as the account: its issuer's token as the
//! bearer, and its issuer named in a header.

use diverge_sdk::civilization::endpoints::identities::list::client::execute::execute;
use diverge_sdk::civilization::endpoints::identities::list::client::request::{Filter, Frame as Request};
use diverge_sdk::civilization::endpoints::identities::list::server::response::Frame as Answer;
use diverge_sdk::identity_diverge_network::{self, ISSUER, ISSUER_HEADER, Issuer, RefreshToken, SERVICE, Subject};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::civilization::{unauthorized, undecided};
use crate::page::{self, Asked};
use crate::state::Shared;
use crate::{identity, store};

/// `list_identities`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct List {
    /// The account whose identities are listed, as `list_accounts`
    /// names it: `<issuer>.<id>`, as `github.12345` is.
    pub account: String,
    /// List only the identities after this one, by `name`. The last
    /// `name` of one answer, to have the next page.
    #[serde(default)]
    pub after: Option<String>,
    /// List only the identities before this one, by `name`. Alone, it
    /// asks for the page that ends just before it.
    #[serde(default)]
    pub before: Option<String>,
    /// How many to answer at most. Absent, 50.
    #[serde(default)]
    pub count: Option<u64>,
}

/// `list_refresh_tokens`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    /// The account the identity is of, as `list_accounts` names it.
    pub account: String,
    /// The identity's name, as `list_identities` gives it: the second
    /// part of its subject.
    pub name: String,
    /// List only the refresh tokens after this one, by `id`. The last
    /// `id` of one answer, to have the next page.
    #[serde(default)]
    pub after: Option<String>,
    /// List only the refresh tokens before this one, by `id`. Alone,
    /// it asks for the page that ends just before it.
    #[serde(default)]
    pub before: Option<String>,
    /// How many to answer at most. Absent, 50.
    #[serde(default)]
    pub count: Option<u64>,
}

/// `delete_refresh_token`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Delete {
    /// The account the identity is of, as `list_accounts` names it.
    pub account: String,
    /// The identity's name, as `list_identities` gives it.
    pub name: String,
    /// The refresh token's `id`, as `list_refresh_tokens` gives it.
    pub id: String,
}

/// What `identity.diverge.network` answered: the status, and the body.
struct Answered {
    status: u16,
    body: Vec<u8>,
}

/// A refusal's code, where the body is one: `{"error":…}`.
fn refusal(body: &[u8]) -> Option<(String, Option<String>)> {
    let refusal: Value = serde_json::from_slice(body).ok()?;
    Some((refusal.get("error")?.as_str()?.to_string(), refusal.get("error_description").and_then(Value::as_str).map(str::to_string)))
}

/// Ask `identity.diverge.network` at `segments`, as the account
/// `token` is of. An answer that could not be had is the failure; a
/// status is the caller's to read.
async fn ask(http: &reqwest::Client, issuer: &Issuer, token: &str, method: Method, segments: &[&str]) -> Result<Answered, String> {
    let unreachable = |error: &dyn std::fmt::Display| format!("identity.diverge.network could not be asked: {error}");
    let mut url = reqwest::Url::parse(SERVICE).map_err(|error| unreachable(&error))?;
    url.path_segments_mut().map_err(|()| unreachable(&"its address has no path"))?.pop_if_empty().extend(segments);
    let response = http.request(method, url).bearer_auth(token).header(ISSUER_HEADER, issuer.name).header(reqwest::header::ACCEPT, "application/json").send().await.map_err(|error| unreachable(&error))?;
    let status = response.status().as_u16();
    let body = response.bytes().await.map_err(|error| unreachable(&error))?.to_vec();
    Ok(Answered { status, body })
}

/// A refusal, said: the code `identity.diverge.network` gave, and what
/// it said of it.
fn refused(answered: &Answered) -> String {
    match refusal(&answered.body) {
        Some((code, description)) => format!("identity.diverge.network refused, `{code}`: {}", description.unwrap_or_default()),
        None => format!("identity.diverge.network answered {}: {}", answered.status, String::from_utf8_lossy(&answered.body)),
    }
}

/// The account a caller named, and its token, good now.
async fn account(state: &Shared, named: &str) -> Result<(&'static Issuer, String), String> {
    let (issuer, id) = store::named(named)?;
    let issuer = identity_diverge_network::issuer(issuer).map_err(|error| error.to_string())?;
    let token = state.store.token(&state.client, &state.http, issuer, id, issuer.presents).await?;
    Ok((issuer, token))
}

/// What the tool does by the list, as a refusal of it says.
const ACT: &str = "list the identities on the civilization's host";

/// Why the identities are listed, for whoever authorizes it.
const WHY: &str = "To see which of an account's identities are signed in on the civilization's host, for `list_identities`.";

/// The subjects of `identity.diverge.network` that are signed in on
/// the civilization's host, as the civilization lists them.
async fn on_civilization(state: &Shared) -> Result<Vec<String>, String> {
    let request = &Request { justification: Some(WHY.to_string()), filter: Filter { issuers: vec![ISSUER.to_string()], ..Filter::default() }, relay: None };
    on_host(state.civilization.open(&state.client, "its identities", |handle| async move { execute(&handle, request).await }).await?)
}

/// The subjects of `identity.diverge.network` a list answered, or why
/// it answered none.
fn on_host(answer: Answer) -> Result<Vec<String>, String> {
    match answer {
        Answer::Listed(identities) => Ok(identities.into_iter().filter(|identity| identity.issuer == ISSUER).map(|identity| identity.subject).collect()),
        Answer::Unauthorized => Err(unauthorized(ACT, None)),
        Answer::UnauthorizedWithMessage(why) => Err(unauthorized(ACT, Some(&why))),
        Answer::UnauthorizedWithError(error) => Err(undecided(ACT, error.0)),
        Answer::Error(error) => Err(error.0.to_string()),
    }
}

/// One identity, as the list answers it: `subject`, the whole of it;
/// `name`, its second part; `refresh_tokens`, in how many places it is
/// signed in; and `on_civilization`, whether one of those is the civilization's
/// host.
fn entry(subject: &Subject, on_civilization: &[String]) -> Value {
    json!({ "subject": subject.subject, "name": subject.name, "refresh_tokens": subject.refresh_tokens, "on_civilization": on_civilization.contains(&subject.subject) })
}

/// `list_identities`: a page of the account's identities, sorted by
/// name, as `identities`, with `more_before` and `more_after`.
///
/// The rules:
///
/// 1. **What is listed is what is signed in somewhere.** An identity
///    with no sign-in left is not there to list.
/// 2. **`on_civilization` is the civilization's word**: whether the subject is
///    among the identities signed in on the civilization's host. The two
///    are asked at once, and the list is answered only when both
///    have answered: an identity is never said to be absent from a
///    civilization that was not asked.
/// 3. **An account with no username owns none.** Its list is empty.
pub async fn list(state: &Shared, parameters: List) -> Result<Value, String> {
    let (issuer, token) = account(state, &parameters.account).await?;
    // Rule 2.
    let (answered, on_civilization) = tokio::join!(ask(&state.http, issuer, &token, Method::GET, &["subjects"]), on_civilization(state));
    let (answered, on_civilization) = (answered?, on_civilization?);
    if answered.status != 200 {
        return Err(refused(&answered));
    }
    #[derive(Deserialize)]
    struct Subjects {
        subjects: Vec<Subject>,
    }
    let mut subjects = serde_json::from_slice::<Subjects>(&answered.body).map_err(|error| format!("identity.diverge.network answered subjects that do not read: {error}"))?.subjects;
    subjects.sort_by(|a, b| a.name.cmp(&b.name));
    let asked = Asked { after: parameters.after.as_deref(), before: parameters.before.as_deref(), count: parameters.count };
    let (subjects, more_before, more_after) = page::cut(subjects, asked, |sorted, cursor| page::by_key(sorted, cursor, |subject| &subject.name))?;
    Ok(page::answered("identities", subjects.iter().map(|subject| entry(subject, &on_civilization)).collect(), more_before, more_after))
}

/// `list_refresh_tokens`: a page of where one identity is signed in,
/// as `refresh_tokens`, sorted by `id`, with `more_before` and
/// `more_after`. An id never changes, so the order holds from one
/// page to the next, whatever is signed in meanwhile. Each is one
/// sign-in: its `id`, which
/// `delete_refresh_token` takes; `created`, when; `ip` and
/// `user_agent`, from where and by what it was begun; `last_used` and
/// `last_ip`, where it was last spent, absent where it never was.
/// Never the token itself.
pub async fn tokens(state: &Shared, parameters: Tokens) -> Result<Value, String> {
    if !identity::named(&parameters.name) {
        return Err(format!("`name` is 1 to 64 of `a-z`, `0-9`, `-` and `_`, and {:?} is not", parameters.name));
    }
    let (issuer, token) = account(state, &parameters.account).await?;
    let answered = ask(&state.http, issuer, &token, Method::GET, &["subjects", &parameters.name, "refresh-tokens"]).await?;
    if answered.status != 200 {
        return Err(refused(&answered));
    }
    #[derive(Deserialize)]
    struct RefreshTokens {
        refresh_tokens: Vec<RefreshToken>,
    }
    let mut refresh_tokens = serde_json::from_slice::<RefreshTokens>(&answered.body).map_err(|error| format!("identity.diverge.network answered refresh tokens that do not read: {error}"))?.refresh_tokens;
    refresh_tokens.sort_by(|a, b| a.id.cmp(&b.id));
    let asked = Asked { after: parameters.after.as_deref(), before: parameters.before.as_deref(), count: parameters.count };
    let (refresh_tokens, more_before, more_after) = page::cut(refresh_tokens, asked, |sorted, cursor| page::by_key(sorted, cursor, |token| &token.id))?;
    Ok(page::answered("refresh_tokens", refresh_tokens.iter().map(|token| json!(token)).collect(), more_before, more_after))
}

/// `delete_refresh_token`: one sign-in of an identity, ended.
///
/// It answers `deleted`: `false` where the identity has no such
/// refresh token, and nothing changed. What ends is that one sign-in:
/// whatever holds it gets no new token. Tokens already issued last
/// until they expire, which is minutes. An identity whose last
/// refresh token is deleted is gone, until it is signed in again.
pub async fn delete(state: &Shared, parameters: Delete) -> Result<Value, String> {
    if !identity::named(&parameters.name) {
        return Err(format!("`name` is 1 to 64 of `a-z`, `0-9`, `-` and `_`, and {:?} is not", parameters.name));
    }
    if parameters.id.is_empty() {
        return Err("`id` is a refresh token's id, as `list_refresh_tokens` gives it, and is not empty".to_string());
    }
    let (issuer, token) = account(state, &parameters.account).await?;
    let answered = ask(&state.http, issuer, &token, Method::DELETE, &["subjects", &parameters.name, "refresh-tokens", &parameters.id]).await?;
    match answered.status {
        200 | 204 => Ok(json!({ "deleted": true })),
        404 if refusal(&answered.body).is_some_and(|(code, _)| code == "not_found") => Ok(json!({ "deleted": false })),
        _ => Err(refused(&answered)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_list_is_a_failure_and_never_an_empty_one() {
        assert_eq!(on_host(Answer::Listed(Vec::new())), Ok(Vec::new()));
        assert_eq!(on_host(Answer::Unauthorized), Err("this tool is not authorized to list the identities on the civilization's host".to_string()));
        assert_eq!(on_host(Answer::UnauthorizedWithMessage("no".to_string())), Err("this tool is not authorized to list the identities on the civilization's host: no".to_string()));
        assert!(on_host(Answer::UnauthorizedWithError(diverge_sdk::shared::error::Error(json!("down")))).expect_err("undecided").contains("could not be decided"));
    }

    #[test]
    fn an_identity_says_whether_it_is_on_the_civilization() {
        let subject = |name: &str, refresh_tokens| Subject { subject: format!("ronald.{name}"), name: name.to_string(), refresh_tokens };
        let on_civilization = vec!["ronald.civilization".to_string()];
        assert_eq!(entry(&subject("civilization", 2), &on_civilization), json!({ "subject": "ronald.civilization", "name": "civilization", "refresh_tokens": 2, "on_civilization": true }));
        assert_eq!(entry(&subject("laptop", 1), &on_civilization), json!({ "subject": "ronald.laptop", "name": "laptop", "refresh_tokens": 1, "on_civilization": false }));
    }

    #[test]
    fn a_refusal_is_read() {
        assert_eq!(refusal(br#"{"error":"not_found","error_description":"no such refresh token"}"#), Some(("not_found".to_string(), Some("no such refresh token".to_string()))));
        assert_eq!(refusal(br#"{"error":"invalid_token"}"#), Some(("invalid_token".to_string(), None)));
        assert_eq!(refusal(b"<html>"), None);
        let answered = Answered { status: 502, body: b"bad gateway".to_vec() };
        assert_eq!(refused(&answered), "identity.diverge.network answered 502: bad gateway");
    }

    #[test]
    fn a_refresh_token_is_answered_whole_and_no_token_is() {
        let token: RefreshToken = serde_json::from_value(json!({ "id": "r1", "created": 5, "ip": "203.0.113.7", "user_agent": "diverge-civilization/1.0.3", "last_used": 9, "last_ip": "203.0.113.7" })).expect("a refresh token");
        assert_eq!(serde_json::to_value(&token).expect("JSON")["id"], "r1");
    }

    #[test]
    fn the_parameters_are_read() {
        assert!(serde_json::from_value::<List>(json!({ "account": "github.12345" })).is_ok());
        assert!(serde_json::from_value::<List>(json!({})).is_err());
        assert!(serde_json::from_value::<Tokens>(json!({ "account": "github.12345", "name": "civilization" })).is_ok());
        assert!(serde_json::from_value::<Delete>(json!({ "account": "github.12345", "name": "civilization", "id": "r1" })).is_ok());
        assert!(serde_json::from_value::<Delete>(json!({ "account": "github.12345", "name": "civilization" })).is_err());
    }
}
