//! The MCP server at `/mcp`: the tools an agent calls.
//!
//! To add a tool: a parameters type, an entry in [`NAMES`] and in
//! [`all`], and an arm in [`call`].

use std::sync::Arc;

use diverge_sdk::identity_diverge_network;
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::state::Shared;
use crate::page::{self, Asked};
use crate::{NAME, identities, identity, sign_in, store};

/// `list_accounts`' parameters.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Accounts {
    /// List only the accounts after this one, by `account`. The last
    /// `account` of one answer, to have the next page.
    #[serde(default)]
    pub after: Option<String>,
    /// List only the accounts before this one, by `account`. Alone, it
    /// asks for the page that ends just before it.
    #[serde(default)]
    pub before: Option<String>,
    /// How many to answer at most. Absent, 50.
    #[serde(default)]
    pub count: Option<u64>,
}

/// `remove_account`'s parameters.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    /// The account, as `list_accounts` names it: `<issuer>.<id>`, as
    /// `github.12345` is.
    pub account: String,
}

/// `set_account_username`'s parameters.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetUsername {
    /// The account, as `list_accounts` names it: `<issuer>.<id>`, as
    /// `github.12345` is.
    pub account: String,
    /// The username: 1 to 39 of `a-z`, `0-9`, `-` and `_`, beginning
    /// and ending with a letter or a digit, with no two of `-` and `_`
    /// next to each other.
    pub username: String,
}

/// Every tool's name, in the order they are listed.
pub const NAMES: [&str; 8] = ["list_accounts", "add_account", "remove_account", "set_account_username", "list_identities", "add_identity", "list_refresh_tokens", "delete_refresh_token"];

/// Every tool, as `tools/list` states them.
pub fn all() -> Vec<Tool> {
    vec![
        tool::<Accounts>(
            "list_accounts",
            "The GitHub and Google accounts this tool keeps, as `accounts`, sorted by `account`: each with `account`, which names it, written `<issuer>.<id>`; `issuer`; `id`; \
             `username`, its username at identity.diverge.network, which is null where it has set none; and `added`, when it was signed in here. No token is ever answered. \
             `count` is how many to answer at most, 50 where absent. `more_after` says there are more: ask again with `after` the last `account` answered. `before` asks for the page that ends just before one. \
             They are the accounts of this tool's namespace: a tool made with the same namespace keeps the same ones, and one made with another keeps none of them.",
        ),
        tool::<sign_in::Add>(
            "add_account",
            "Add a GitHub or a Google account, which a person signs in. The tool asks the issuer for a code and puts a request to `recipients`, or to everyone where none is named, \
             that gives the page to open and the code to enter there. It then waits until somebody has signed in, and withdraws the request. \
             `recipients` may name accounts, agents and tools, each named or by tag, more than one of each. \
             `timeout_seconds` is how long to wait: absent, and at most, for as long as the code is good, about fifteen minutes at GitHub and thirty at Google. \
             Answers the account: `account`, `issuer`, `id` and `username`. An account signed in again replaces what was kept of it. \
             A sign-in that is denied, that nobody makes in time, or whose request would go to nobody, is this tool's error, and nothing is kept.",
        ),
        tool::<Remove>(
            "remove_account",
            "Forget an account this tool keeps, by its `account` as `list_accounts` names it. Answers `removed`, false where no such account was kept. \
             Its sign-in is deleted here and ended nowhere else: the account stays signed in at its issuer, and what it signed in elsewhere stays signed in. It cannot be undone: the account is signed in again to have it back.",
        ),
        tool::<SetUsername>(
            "set_account_username",
            "Set an account's username at identity.diverge.network: the first part of every identity of its, and its namespace at the registry. \
             ONCE AND FOR GOOD: a username is never changed and never given up, so be sure of it, and ask the account's owner where it is not yours to choose. \
             `account` is the account, as `list_accounts` names it, where its `username` is null. Answers `account` and `username`, as it was set. \
             An account that already has one, and a username that is taken or may be none, are refused, and nothing changes.",
        ),
        tool::<identities::List>(
            "list_identities",
            "The identities an account owns at identity.diverge.network, as `identities`, sorted by `name`: each with `subject`, which is `<username>.<name>`; `name`; `refresh_tokens`, in how many places it is signed in; and `on_civilization`, whether the civilization's host is one of them. \
             `account` is the account, as `list_accounts` names it. Only an identity signed in somewhere is listed: one with no sign-in left is gone until it is signed in again. \
             `count` is how many to answer at most, 50 where absent. `more_after` says there are more: ask again with `after` the last `name` answered. `before` asks for the page that ends just before one. \
             An account with no username owns none.",
        ),
        tool::<identity::Add>(
            "add_identity",
            "Add an identity to the civilization: sign a subject of identity.diverge.network in on the civilization's host, as one of this tool's accounts, and wait for it. \
             `account` is the account, as `list_accounts` names it, and `name` is the identity's name: the identity is `<username>.<name>`, where the username is the account's. \
             A name never used before begins a new identity; one used before signs the same identity in again. Nobody enters a code: the tool approves the login itself, as the account. \
             Answers the identity: `issuer` and `subject`. An account that has set no username owns no identity, and is refused.",
        ),
        tool::<identities::Tokens>(
            "list_refresh_tokens",
            "Where one identity is signed in, as `refresh_tokens`, sorted by `id`: one for each sign-in, with its `id`; `created`, when; `ip` and `user_agent`, from where and by what it was begun; and `last_used` and `last_ip`, where it was last spent. \
             `account` is the account, as `list_accounts` names it, and `name` the identity's name, as `list_identities` gives it. Times are seconds since 1970. The token itself is never answered. \
             `count` is how many to answer at most, 50 where absent. `more_after` says there are more: ask again with `after` the last `id` answered. `before` asks for the page that ends just before one.",
        ),
        tool::<identities::Delete>(
            "delete_refresh_token",
            "End one sign-in of an identity: delete the refresh token `id`, as `list_refresh_tokens` gives it, of the identity `name` of `account`. Answers `deleted`, false where the identity has no such refresh token. \
             Whatever holds that sign-in gets no new token, and stops working as the identity within minutes: on the civilization's host, that is the civilization's own use of it. It cannot be undone: the identity is signed in again, with `add_identity` for the civilization's host. \
             An identity whose last refresh token is deleted is gone until it is signed in again.",
        ),
    ]
}

/// Call the tool `name` with `arguments`. A tool's own failure is its
/// error result, for the agent to read.
async fn call(state: &Shared, name: &str, arguments: JsonObject) -> CallToolResult {
    let outcome = async {
        Ok(match name {
            "list_accounts" => {
                let asked: Accounts = parameters(arguments)?;
                let asked = Asked { after: asked.after.as_deref(), before: asked.before.as_deref(), count: asked.count };
                let (accounts, more_before, more_after) = state.store.list(&state.client, &state.http, asked).await?;
                page::answered("accounts", accounts.iter().map(|account| json!(account)).collect(), more_before, more_after)
            }
            "add_account" => sign_in::add(state, parameters(arguments)?).await?,
            "remove_account" => {
                let remove: Remove = parameters(arguments)?;
                let (issuer, id) = store::named(&remove.account)?;
                json!({ "removed": state.store.remove(&state.client, issuer, id).await? })
            }
            "set_account_username" => {
                let set: SetUsername = parameters(arguments)?;
                let (issuer, id) = store::named(&set.account)?;
                let issuer = identity_diverge_network::issuer(issuer).map_err(|error| error.to_string())?;
                json!({ "account": set.account, "username": state.store.set_username(&state.client, &state.http, issuer, id, &set.username).await? })
            }
            "list_identities" => identities::list(state, parameters(arguments)?).await?,
            "add_identity" => identity::add(state, parameters(arguments)?).await?,
            "list_refresh_tokens" => identities::tokens(state, parameters(arguments)?).await?,
            "delete_refresh_token" => identities::delete(state, parameters(arguments)?).await?,
            _ => return Err(format!("there is no tool named {name}")),
        })
    }
    .await;
    match outcome {
        Ok(Value::String(said)) => CallToolResult::success(vec![ContentBlock::text(said)]),
        Ok(value) => CallToolResult::structured(value),
        Err(why) => CallToolResult::error(vec![ContentBlock::text(why)]),
    }
}

/// A tool, its input schema the JSON Schema of its parameters.
fn tool<P: JsonSchema>(name: &'static str, description: &'static str) -> Tool {
    let schema = serde_json::to_value(schemars::schema_for!(P)).ok().and_then(|value| value.as_object().cloned()).unwrap_or_default();
    Tool::new(name, description, Arc::new(schema))
}

/// The call's arguments, read as the tool's parameters.
fn parameters<P: DeserializeOwned>(arguments: JsonObject) -> Result<P, String> {
    serde_json::from_value(Value::Object(arguments)).map_err(|error| format!("the parameters are not what this tool takes: {error}"))
}

/// The MCP server: one for each session the proxy opens, all sharing
/// the container's state.
#[derive(Clone)]
pub struct Server(pub Shared);

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(Implementation::new(NAME, env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, _context: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(all()))
    }

    async fn call_tool(&self, request: CallToolRequestParams, _context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        if !NAMES.contains(&request.name.as_ref()) {
            return Err(ErrorData::invalid_params(format!("there is no tool named {}", request.name), None));
        }
        Ok(CallToolResponse::from(call(&self.0, &request.name, request.arguments.unwrap_or_default()).await))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_a_tool_and_no_description_breaks_a_line() {
        let tools = all();
        assert_eq!(tools.iter().map(|tool| tool.name.as_ref()).collect::<Vec<_>>(), NAMES);
        for tool in &tools {
            let description = tool.description.as_deref().unwrap_or_default();
            assert!(!description.is_empty() && !description.contains('\n') && !description.contains("  "), "{}: {description:?}", tool.name);
        }
    }

}
