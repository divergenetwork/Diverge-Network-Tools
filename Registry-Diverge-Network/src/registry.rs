//! `registry.diverge.network`, asked.

use reqwest::Method;
use serde_json::Value;

use crate::auth::Credential;

/// Where the registry is.
pub const REGISTRY: &str = "https://registry.diverge.network";

/// The registry's host, as an image's reference names it.
pub const HOST: &str = "registry.diverge.network";

/// What the registry answered: the status, and the body.
pub struct Answered {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answered {
    /// The body, as JSON.
    pub fn json(&self) -> Result<Value, String> {
        serde_json::from_slice(&self.body).map_err(|error| format!("the registry answered what does not read as JSON: {error}"))
    }

    /// The body, as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// A refusal, said: every `{"code","message"}` of the registry's
    /// `errors`, or the status and the body where it is not that.
    pub fn refused(&self) -> String {
        let said: Vec<String> = serde_json::from_slice::<Value>(&self.body)
            .ok()
            .and_then(|body| body.get("errors").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|error| Some(format!("{}: {}", error.get("code")?.as_str()?, error.get("message").and_then(Value::as_str).unwrap_or_default())))
            .collect();
        if said.is_empty() { format!("the registry answered {}: {}", self.status, self.text()) } else { format!("the registry refused, {}: {}", self.status, said.join("; ")) }
    }
}

/// Ask the registry: `method` at `segments`, with `query` and, where
/// there is one, a JSON `body`, as `credential` or as nobody. An
/// answer that is no success is the failure, as the registry said it.
pub async fn ask(http: &reqwest::Client, method: Method, segments: &[&str], query: &[(&str, String)], body: Option<&Value>, credential: Option<&Credential>) -> Result<Answered, String> {
    let unreachable = |error: &dyn std::fmt::Display| format!("the registry could not be asked: {error}");
    let mut url = reqwest::Url::parse(REGISTRY).map_err(|error| unreachable(&error))?;
    url.path_segments_mut().map_err(|()| unreachable(&"its address has no path"))?.pop_if_empty().extend(segments);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query.iter().map(|(name, value)| (*name, value.as_str())));
    }
    let mut request = http.request(method, url).header(reqwest::header::ACCEPT, "application/json");
    if let Some(credential) = credential {
        request = request.header(reqwest::header::AUTHORIZATION, credential.bearer());
    }
    if let Some(body) = body {
        request = request.json(body);
    }
    let response = request.send().await.map_err(|error| unreachable(&error))?;
    let answered = Answered { status: response.status().as_u16(), body: response.bytes().await.map_err(|error| unreachable(&error))?.to_vec() };
    match answered.status {
        200..300 => Ok(answered),
        // Asked as nobody, the registry says the same of what is not
        // there and of what is private.
        401 if credential.is_none() => Err("the registry has no such thing that anyone may read: it is not there, or it is private".to_string()),
        _ => Err(answered.refused()),
    }
}

/// Whether `name` may be a namespace's, a repository's or a tag's part
/// of a path: not empty, and with nothing that leaves its place in
/// one. What a name may be beyond that is the registry's to say.
pub fn named(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && !name.contains(['/', '?', '#', '%', ' ']) && name != "." && name != ".."
}

/// A list the registry pages, as a tool answers it: its items under
/// `name`, how many there are in all, which page this is, and whether
/// there is a page before it and after it.
pub fn page(name: &str, page: u64, answered: &Value) -> Value {
    serde_json::json!({
        name: answered.get("results").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
        "count": answered.get("count").cloned().unwrap_or(Value::Null),
        "page": page,
        "more_before": answered.get("previous").is_some_and(|previous| !previous.is_null()),
        "more_after": answered.get("next").is_some_and(|next| !next.is_null()),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_refusal_is_said_as_the_registry_said_it() {
        let refused = Answered { status: 409, body: br#"{"errors":[{"code":"NAME_INVALID","message":"a repository of that name exists"}]}"#.to_vec() };
        assert_eq!(refused.refused(), "the registry refused, 409: NAME_INVALID: a repository of that name exists");
        let other = Answered { status: 502, body: b"bad gateway".to_vec() };
        assert_eq!(other.refused(), "the registry answered 502: bad gateway");
    }

    #[test]
    fn what_a_name_may_be_in_a_path() {
        for name in ["ronald", "my-tool", "a.b_c", "1.4", "latest"] {
            assert!(named(name), "{name}");
        }
        for name in ["", "a/b", "..", "a b", "a?b", "a%2fb"] {
            assert!(!named(name), "{name}");
        }
    }

    #[test]
    fn a_page_is_answered_with_what_is_either_side() {
        let answered = json!({ "count": 23, "next": "https://…?page=3", "previous": null, "results": [{ "name": "courier" }] });
        assert_eq!(page("repositories", 2, &answered), json!({ "repositories": [{ "name": "courier" }], "count": 23, "page": 2, "more_before": false, "more_after": true }));
    }
}
