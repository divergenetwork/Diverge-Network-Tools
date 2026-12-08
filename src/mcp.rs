//! The MCP server at `/mcp`: the tools an agent calls.
//!
//! To add a tool: a parameters type, an entry in [`NAMES`] and in
//! [`all`], and an arm in [`call`].

use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::state::Shared;
use crate::{NAME, sign_in};

/// The parameters of a tool that takes none.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Nothing {}

/// `remove_account`'s parameters.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    /// The account, as `list_accounts` names it: `<issuer>.<id>`, as
    /// `github.12345` is.
    pub account: String,
}

/// Every tool's name, in the order they are listed.
pub const NAMES: [&str; 3] = ["list_accounts", "add_account", "remove_account"];

/// Every tool, as `tools/list` states them.
pub fn all() -> Vec<Tool> {
    vec![
        tool::<Nothing>(
            "list_accounts",
            "The GitHub and Google accounts this tool keeps, as `accounts`: each with `account`, which names it, written `<issuer>.<id>`; `issuer`; `id`; \
             `username`, its username at identity.diverge.network, null where it has set none; and `added`, when it was signed in here. No token is ever answered. \
             Every tool of this image on the daemon keeps the same accounts.",
        ),
        tool::<sign_in::Add>(
            "add_account",
            "Add a GitHub or a Google account, which a person signs in. The tool asks the issuer for a code and puts a request to `recipients`, or to everyone where none is named, \
             that gives the page to open and the code to enter there. It then waits until somebody has signed in, and withdraws the request. \
             `recipients` may name accounts, agents, standalone tools and dependency tools, by name or by tag, more than one of each. \
             `timeout_seconds` is how long to wait: absent, and at most, for as long as the code is good, about fifteen minutes at GitHub and thirty at Google. \
             Answers the account: `account`, `issuer`, `id` and `username`. An account signed in again replaces what was kept of it. \
             A sign-in that is denied, that nobody makes in time, or whose request would go to nobody, is this tool's error, and nothing is kept.",
        ),
        tool::<Remove>(
            "remove_account",
            "Forget an account this tool keeps, by its `account` as `list_accounts` names it. Answers `removed`, false where no such account was kept. \
             Its sign-in is deleted here and ended nowhere else: the account stays signed in at its issuer, and what it signed in elsewhere stays signed in. It cannot be undone: the account is signed in again to have it back.",
        ),
    ]
}

/// An account's issuer and its id there, from `<issuer>.<id>`. The id
/// is everything after the first period.
fn named(account: &str) -> Result<(&str, &str), String> {
    match account.split_once('.') {
        Some((issuer, id)) if !issuer.is_empty() && !id.is_empty() => Ok((issuer, id)),
        _ => Err(format!("`account` is `<issuer>.<id>`, as `github.12345` is, and {account:?} is not")),
    }
}

/// Call the tool `name` with `arguments`. A tool's own failure is its
/// error result, for the agent to read.
async fn call(state: &Shared, name: &str, arguments: JsonObject) -> CallToolResult {
    let outcome = async {
        Ok(match name {
            "list_accounts" => {
                parameters::<Nothing>(arguments)?;
                json!({ "accounts": state.store.list(&state.client, &state.http).await? })
            }
            "add_account" => sign_in::add(state, parameters(arguments)?).await?,
            "remove_account" => {
                let remove: Remove = parameters(arguments)?;
                let (issuer, id) = named(&remove.account)?;
                json!({ "removed": state.store.remove(&state.client, issuer, id).await? })
            }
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

    #[test]
    fn an_account_is_its_issuer_and_its_id() {
        assert_eq!(named("github.12345"), Ok(("github", "12345")));
        assert_eq!(named("google.1.2"), Ok(("google", "1.2")));
        for account in ["github", "github.", ".12345", ""] {
            assert!(named(account).is_err(), "{account}");
        }
    }
}
