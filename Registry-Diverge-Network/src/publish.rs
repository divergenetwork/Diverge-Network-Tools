//! `publish_image`: images in the civilization's Stores, published to the
//! registry as one image.
//!
//! The registry takes a push from `docker` and from a Diverge
//! provider, and from nothing this tool is. So the tool asks the
//! civilization: its `images publish` gathers the images from wherever they
//! are, merges several into one, and has a provider push the result,
//! with the credential the tool hands it.

use diverge_sdk::civilization::agent_log::Identity;
use diverge_sdk::civilization::endpoints::images::publish::client::execute::execute;
use diverge_sdk::civilization::endpoints::images::publish::client::request::{Credential, Frame as Request, Part};
use diverge_sdk::civilization::endpoints::images::publish::server::response::Frame as Answer;
use diverge_sdk::shared::containers::request::Reference;
use futures_util::StreamExt as _;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::registry::{HOST, named};
use crate::state::Shared;
use crate::auth;

/// `publish_image`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Publish {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there. It is there already:
    /// `create_repository` makes one.
    pub repository: String,
    /// The images, each by its digest in a Store of the civilization's, with
    /// the platforms taken of it where not all. One image with all its
    /// platforms is published as it is. Several are merged into one
    /// multi-platform image, whose digest is new.
    pub images: Vec<Part>,
    /// The tags to put on it, as `1.4` and `latest` are. Absent, none:
    /// it is published by its digest alone.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The provider to publish from, by its identity. Absent, the
    /// civilization picks one.
    #[serde(default)]
    pub provider: Option<Identity>,
    /// The account to publish as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent, the account
    /// whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `publish_image`: the image published, as `published`: its `digest`,
/// which a template names; its `reference`; its `tags`; and the
/// `provider` it was done on.
pub async fn publish(state: &Shared, parameters: Publish) -> Result<Value, String> {
    if !named(&parameters.namespace) || !named(&parameters.repository) {
        return Err("`namespace` is an account's username and `repository` a repository's name there".to_string());
    }
    if parameters.images.is_empty() {
        return Err("`images` names at least one image, by its digest".to_string());
    }
    let credential = auth::of(state, parameters.account.as_deref().unwrap_or(&parameters.namespace)).await?;
    let reference = Reference { registry: HOST.to_string(), name: format!("{}/{}", parameters.namespace, parameters.repository) };
    let request = Request { images: parameters.images, reference, tags: parameters.tags, credential: Some(Credential { username: credential.issuer, password: credential.token }), provider: parameters.provider, relay: None };
    let request = &request;
    let mut answers = state.civilization.open(&state.client, "the publish", |handle| async move { execute(&handle, request).await }).await?;
    loop {
        let why = match answers.next().await {
            // Progress: a blob moved, platforms landed, images merged,
            // a blob the registry took.
            Some(Ok(Answer::Blob(_) | Answer::Added(_) | Answer::Merged(_) | Answer::Uploaded(_))) => continue,
            Some(Ok(Answer::Published(published))) => return Ok(json!({ "published": published })),
            Some(Ok(Answer::Forbidden)) => "the civilization does not let the tool publish images".to_string(),
            Some(Ok(Answer::NotFound)) => "the civilization has no record of the provider named".to_string(),
            Some(Ok(Answer::NoProvider)) => "no provider the civilization reaches keeps a Store and uses the registry".to_string(),
            Some(Ok(Answer::RegistryUnlisted)) => "the provider named does not use the registry".to_string(),
            Some(Ok(Answer::Unsupported)) => "the provider named keeps no Store".to_string(),
            Some(Ok(Answer::Unavailable)) => "an image named, or a platform taken of it, is in no Store the civilization reaches".to_string(),
            Some(Ok(Answer::PlatformRepeated)) => "two of the images take the same platform".to_string(),
            Some(Ok(Answer::PlatformNotFound)) => "a platform named is not one that image has".to_string(),
            Some(Ok(Answer::InsufficientCapacity)) => "the provider's Store has no room to gather the images".to_string(),
            Some(Ok(Answer::ProofFailed)) => "a source did not prove it holds what it sent".to_string(),
            Some(Ok(Answer::Malformed)) => "what was to be published is no image the registry takes, or a tag or the repository's name is none".to_string(),
            Some(Ok(Answer::Unauthorized)) => "the registry refused the account's credential".to_string(),
            Some(Ok(Answer::Denied)) => "the registry does not let the account write to that repository: it is not there, or is another account's".to_string(),
            Some(Ok(Answer::Error(error))) => error.0.to_string(),
            Some(Err(error)) => error.to_string(),
            None => "the civilization ended the publish before saying how it ended".to_string(),
        };
        return Err(format!("nothing was published: {why}"));
    }
}
