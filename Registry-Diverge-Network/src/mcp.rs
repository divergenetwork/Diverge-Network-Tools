//! The MCP server at `/mcp`: the tools an agent calls.
//!
//! A tool made with an identity tool has all of them. One made with none
//! acts as no account, so it has those that read, and they take none.
//!
//! To add a tool: a parameters type, an entry in [`READING`] and in
//! [`reading`], or in [`ACTING`] and in [`acting`], and an arm in
//! [`call`].

use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::state::Shared;
use crate::{NAME, publish, tools};

/// The tools that read, by name, in the order they are listed.
const READING: [&str; 10] = ["browse_repositories", "list_repositories", "get_repository", "list_tags", "get_tag", "list_manifests", "get_image", "get_image_readme", "get_image_schema", "find_digest"];

/// The tools that act as an account, by name, in the order they are
/// listed after those that read: what changes a namespace, and what
/// stars.
const ACTING: [&str; 13] = ["create_repository", "set_repository_visibility", "delete_repository", "delete_tag", "delete_manifest", "patch_manifest", "list_publishers", "add_publisher", "remove_publisher", "publish_image", "star_repository", "unstar_repository", "has_starred"];

/// What a tool that reads says of its `account`, where it takes one.
const AS_ACCOUNT: &str = " With no `account` it reads as nobody, what anyone may. With one, it reads as that account, its private repositories too.";

/// Whether there is a tool `name`, where there is an identity tool or
/// there is none.
fn served(name: &str, identity: bool) -> bool {
    READING.contains(&name) || identity && ACTING.contains(&name)
}

/// Every tool, as `tools/list` states them, where there is an identity
/// tool or there is none.
fn all(identity: bool) -> Vec<Tool> {
    let mut tools = reading();
    for tool in &mut tools {
        if identity {
            tool.description = tool.description.take().map(|description| format!("{description}{AS_ACCOUNT}").into());
        } else if let Some(Value::Object(parameters)) = Arc::make_mut(&mut tool.input_schema).get_mut("properties") {
            parameters.shift_remove("account");
        }
    }
    if identity {
        tools.extend(acting());
    }
    tools
}

/// The tools that read.
fn reading() -> Vec<Tool> {
    vec![
        tool::<tools::Browse>(
            "browse_repositories",
            "Every namespace's public repositories of one `type`, `agent` or `tool`, as `repositories`: each with `namespace`, `name`, `type`, `star_count`, `pull_count`, `latest_diverge_version`, `github_source`, `{repository}`, the GitHub repository its newest image is stated as built from, or null, and when it was made and last pushed to. \
             `sort_by` is `created`, `updated`, `stars` or `pulls`, the highest first, and `updated` where absent. A page is 10: `page` says which, from 1, and the answer says `count`, how many there are in all, and `more_before` and `more_after`. \
             With `diverge_version`, only the repositories that support that version of Diverge: those with an image stated as built for exactly it, sorted and paged as the rest.",
        ),
        tool::<tools::List>(
            "list_repositories",
            "One namespace's public repositories, as `repositories`, each as `browse_repositories` answers one. `namespace` is an account's username. \
             `sort_by` is `created`, `updated`, `stars` or `pulls`, the highest first, and `updated` where absent. A page is 10: `page` says which, from 1, and the answer says `count`, `more_before` and `more_after`. \
             With `diverge_version`, only the repositories that support that version of Diverge: those with an image stated as built for exactly it, sorted and paged as the rest.",
        ),
        tool::<tools::Repository>(
            "get_repository",
            "One repository: `namespace`, `name`, `is_private`, `type`, which is `agent`, `tool` or null where no image was pushed yet, `star_count`, `pull_count`, `latest_diverge_version`, `github_source`, `{repository}`, the GitHub repository its newest image is stated as built from, or null, and when it was made and last pushed to.",
        ),
        tool::<tools::Tags>(
            "list_tags",
            "A repository's tags, as `tags`, sorted by name without regard to case. `count` is how many to answer at most, 50 where absent. `more_after` says there are more: ask again with `after` the last tag answered. \
             With `diverge_version`, only the tags that name an image stated as built for that version of Diverge or a lower one, as `list_manifests` narrows them: read from every such image, one request of the registry for each 10.",
        ),
        tool::<tools::Tag>(
            "get_tag",
            "One tag: its `name`; `digest`, the image it names, which is what a Diverge template names; `diverge_version`, the version of Diverge that image is stated as built for, or null; `github_source`, the GitHub `repository` and `commit` it is stated as built from, or null; and when it was first and last pushed.",
        ),
        tool::<tools::Manifests>(
            "list_manifests",
            "A repository's images, as `manifests`, the newest first: each with `digest`, `media_type`, `diverge_version`, `github_source`, its GitHub `repository` and `commit` or null, `pull_count`, the `tags` that name it, and `images`, one for each platform with its `os`, `architecture` and `size`. \
             With `diverge_version`, only the images stated as built for that version of Diverge or a lower one, the highest version first: the first is the one to run on that version. \
             A page is 10: `page` says which, from 1, and the answer says `count`, `more_before` and `more_after`.",
        ),
        tool::<tools::Image>(
            "get_image",
            "What an image says of itself, from its `DIVERGE.md`: `type`, `name`, `description`, `memory` and `disk` in bytes, and, where it states them, a tool's `mode`, `scope`, `frontend` and `api`, and an agent's `chat` and `structured_decisions`. \
             `reference` is a tag or a digest; absent, the repository's own image, the one most recently pushed with a tag.",
        ),
        tool::<tools::Image>(
            "get_image_readme",
            "An image's readme: the body of its `DIVERGE.md`, as Markdown. It says what the image does, the tools it serves and which of its arguments carry a credential. Read it before making an agent or a tool of the image. \
             `reference` is a tag or a digest; absent, the repository's own image.",
        ),
        tool::<tools::Image>(
            "get_image_schema",
            "The JSON Schema of an image's arguments, as `schema`: what the `arguments` of a template of the image may be. \
             `reference` is a tag or a digest; absent, the repository's own image.",
        ),
        tool::<tools::Digest>(
            "find_digest",
            "Where an image is, by its `digest`: every public repository that holds it, and in each the tags that name it. A digest held only in private repositories is not found.",
        ),
    ]
}

/// The tools that act as an account.
fn acting() -> Vec<Tool> {
    vec![
        tool::<tools::Create>(
            "create_repository",
            "Make a repository, `repository`, in `namespace`. It is public unless `is_private` is true: a Diverge provider pulls as nobody, so an image in a private repository runs on no one's provider. \
             A repository is an agent's or a tool's, fixed for good by the first image pushed to it. Answers the repository. One of that name already there is refused. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Visibility>(
            "set_repository_visibility",
            "Make a repository private, or public, by `is_private`. Answers the repository. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Repository>(
            "delete_repository",
            "Delete a repository, with its tags, its publishers and its stars. It cannot be undone: one made again under its name is a new one, with none of them. Answers `deleted`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Tag>(
            "delete_tag",
            "Remove a tag from a repository. The image it named stays, by its digest. Answers `deleted`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Manifest>(
            "delete_manifest",
            "Remove an image from a repository, by its `digest`, with the tags that name it. It cannot be undone: the image is published again to have it back. Answers `deleted`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::PatchManifest>(
            "patch_manifest",
            "Change what is stated of an image: `diverge_version`, the version of Diverge it is built for, one Diverge has released; and `github_source`, the GitHub source it is built from, `{repository, commit}`, the repository as `owner/name` and the commit's whole hash. \
             Give either or both: null clears one, and one left out is left as it is. `digest` is the image's, as `list_manifests` gives it. The registry asks GitHub that the repository is public and has the commit. Answers the manifest. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Repository>(
            "list_publishers",
            "A repository's publishers, as `publishers`: who else may push to it, each a GitHub repository, with its `id`, `owner_id`, `repository_id` and `environment`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::AddPublisher>(
            "add_publisher",
            "Name a GitHub repository as a publisher of a repository, so that its workflows may push to it with no secret. `owner_id` and `repository_id` are GitHub's own ids, as numbers. `environment`, where given, admits only jobs that run in that GitHub environment. \
             Answers the publisher, with its `id`. At most 16 to a repository, and no two the same. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::RemovePublisher>(
            "remove_publisher",
            "Remove a publisher from a repository, by its `id` as `list_publishers` gives it. Answers `removed`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<publish::Publish>(
            "publish_image",
            "Publish images to a repository, from the civilization's Stores: `images`, each by its `digest` with the `platforms` taken of it where not all, and the `tags` to put on the result. One image with all its platforms is published as it is; several are merged into one multi-platform image, whose digest is new. \
             The civilization gathers the images from wherever they are and has a provider push them: `provider` names one, and the civilization picks where it is absent. The repository is there already. Answers `published`: the `digest`, which a template names, the `reference`, the `tags` and the `provider`. \
             It is done as the account whose username `namespace` is, or as `account` where one is named.",
        ),
        tool::<tools::Star>(
            "star_repository",
            "Star a repository, as `account`: an account's username, or the account as the identity tool names it. Starring twice changes nothing. Answers `has_starred`.",
        ),
        tool::<tools::Star>(
            "unstar_repository",
            "Remove the star `account` gave a repository. Answers `has_starred`.",
        ),
        tool::<tools::Star>(
            "has_starred",
            "Whether `account` starred a repository, as `has_starred`.",
        ),
    ]
}

/// Call the tool `name` with `arguments`. A tool's own failure is its
/// error result, for the agent to read.
async fn call(state: &Shared, name: &str, arguments: JsonObject) -> CallToolResult {
    let outcome: Result<Value, String> = async {
        if state.identity().is_none() && arguments.get("account").is_some_and(|account| !account.is_null()) {
            return Err("this tool was made with no identity tool, so it reads only what is public: leave `account` out".to_string());
        }
        Ok(match name {
            "browse_repositories" => tools::browse(state, parameters(arguments)?).await?,
            "list_repositories" => tools::list(state, parameters(arguments)?).await?,
            "get_repository" => tools::get(state, parameters(arguments)?).await?,
            "list_tags" => tools::tags(state, parameters(arguments)?).await?,
            "get_tag" => tools::tag(state, parameters(arguments)?).await?,
            "list_manifests" => tools::manifests(state, parameters(arguments)?).await?,
            "get_image" => tools::image(state, parameters(arguments)?).await?,
            "get_image_readme" => tools::readme(state, parameters(arguments)?).await?,
            "get_image_schema" => tools::schema(state, parameters(arguments)?).await?,
            "find_digest" => tools::digest(state, parameters(arguments)?).await?,
            "create_repository" => tools::create(state, parameters(arguments)?).await?,
            "set_repository_visibility" => tools::visibility(state, parameters(arguments)?).await?,
            "delete_repository" => tools::delete(state, parameters(arguments)?).await?,
            "delete_tag" => tools::delete_tag(state, parameters(arguments)?).await?,
            "delete_manifest" => tools::delete_manifest(state, parameters(arguments)?).await?,
            "patch_manifest" => tools::patch_manifest(state, parameters(arguments)?).await?,
            "list_publishers" => tools::publishers(state, parameters(arguments)?).await?,
            "add_publisher" => tools::add_publisher(state, parameters(arguments)?).await?,
            "remove_publisher" => tools::remove_publisher(state, parameters(arguments)?).await?,
            "publish_image" => publish::publish(state, parameters(arguments)?).await?,
            "star_repository" => tools::star_repository(state, parameters(arguments)?).await?,
            "unstar_repository" => tools::unstar_repository(state, parameters(arguments)?).await?,
            "has_starred" => tools::has_starred(state, parameters(arguments)?).await?,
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
        Ok(ListToolsResult::with_all_items(all(self.0.identity().is_some())))
    }

    async fn call_tool(&self, request: CallToolRequestParams, _context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        if !served(&request.name, self.0.identity().is_some()) {
            return Err(ErrorData::invalid_params(format!("there is no tool named {}", request.name), None));
        }
        Ok(CallToolResponse::from(call(&self.0, &request.name, request.arguments.unwrap_or_default()).await))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of `tools`.
    fn names(tools: &[Tool]) -> Vec<&str> {
        tools.iter().map(|tool| tool.name.as_ref()).collect()
    }

    #[test]
    fn every_name_is_a_tool_and_no_description_breaks_a_line() {
        for (tools, expected) in [(all(true), [READING.as_slice(), ACTING.as_slice()].concat()), (all(false), READING.to_vec())] {
            assert_eq!(names(&tools), expected);
            for tool in &tools {
                let description = tool.description.as_deref().unwrap_or_default();
                assert!(!description.is_empty() && !description.contains('\n') && !description.contains("  "), "{}: {description:?}", tool.name);
            }
        }
    }

    #[test]
    fn a_tool_that_reads_takes_an_account_only_where_there_is_an_identity_tool() {
        let takes = |tool: &Tool| tool.input_schema["properties"].get("account").is_some();
        let says = |tool: &Tool| tool.description.as_deref().unwrap_or_default().contains("`account`");
        for tool in all(true) {
            assert!(takes(&tool) && says(&tool), "{}", tool.name);
        }
        for tool in all(false) {
            assert!(!takes(&tool) && !says(&tool), "{}", tool.name);
        }
    }

    #[test]
    fn a_tool_that_acts_as_an_account_is_there_only_with_an_identity_tool() {
        for name in ACTING {
            assert!(served(name, true) && !served(name, false), "{name}");
        }
        for name in READING {
            assert!(served(name, true) && served(name, false), "{name}");
        }
        assert!(!served("no_such_tool", true));
    }

    #[tokio::test]
    async fn a_read_given_an_account_is_refused_where_there_is_no_identity_tool() {
        let state = Shared::default();
        let arguments = |value: Value| value.as_object().expect("an object").clone();
        let said = |result: CallToolResult| serde_json::to_string(&result).expect("JSON");
        let refused = call(&state, "get_repository", arguments(serde_json::json!({ "namespace": "ronald", "repository": "notes", "account": "ronald" }))).await;
        assert!(said(refused).contains("made with no identity tool"));
        // An absent one written as null is none: the call goes on, to its own refusal.
        let page = call(&state, "browse_repositories", arguments(serde_json::json!({ "type": "tool", "page": 0, "account": null }))).await;
        assert!(said(page).contains("`page` is from 1"));
    }
}
