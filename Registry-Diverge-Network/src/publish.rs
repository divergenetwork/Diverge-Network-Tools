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

use crate::civilization::{unauthorized, undecided};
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
    let justification = justification(&reference.name);
    let request = Request { images: parameters.images, reference, tags: parameters.tags, credential: Some(Credential { username: credential.issuer, password: credential.token }), provider: parameters.provider, justification: Some(justification), relay: None };
    let request = &request;
    let mut answers = state.civilization.open(&state.client, "the publish", |handle| async move { execute(&handle, request).await }).await?;
    loop {
        let ended = match answers.next().await {
            Some(Ok(answer)) => ended(answer),
            Some(Err(error)) => Err(error.to_string()),
            None => Err("the civilization ended the publish before saying how it ended".to_string()),
        };
        match ended {
            Ok(None) => {}
            Ok(Some(published)) => return Ok(published),
            Err(why) => return Err(format!("nothing was published: {why}")),
        }
    }
}

/// What the tool does by the publish, as a refusal of it says.
const ACT: &str = "publish images";

/// Why an image is published to `repository`, for whoever authorizes it.
fn justification(repository: &str) -> String {
    format!("To publish an image to `{repository}` at {HOST}, for `publish_image`.")
}

/// How an answer ends the publish: with what was published, or with why
/// nothing was. `Ok(None)` is progress, and ends nothing.
fn ended(answer: Answer) -> Result<Option<Value>, String> {
    Err(match answer {
        // Progress: a blob moved, platforms landed, images merged, a
        // blob the registry took.
        Answer::Blob(_) | Answer::Added(_) | Answer::Merged(_) | Answer::Uploaded(_) => return Ok(None),
        Answer::Published(published) => return Ok(Some(json!({ "published": published }))),
        Answer::Unauthorized => unauthorized(ACT, None),
        Answer::UnauthorizedWithMessage(why) => unauthorized(ACT, Some(&why)),
        Answer::UnauthorizedWithError(error) => undecided(ACT, error.0),
        Answer::NotFound => "the civilization has no record of the provider named".to_string(),
        Answer::NoProvider => "no provider the civilization reaches keeps a Store and uses the registry".to_string(),
        Answer::RegistryUnlisted => "the provider named does not use the registry".to_string(),
        Answer::Unsupported => "the provider named keeps no Store".to_string(),
        Answer::Unavailable => "an image named, or a platform taken of it, is in no Store the civilization reaches".to_string(),
        Answer::PlatformRepeated => "two of the images take the same platform".to_string(),
        Answer::PlatformNotFound => "a platform named is not one that image has".to_string(),
        Answer::InsufficientCapacity => "the provider's Store has no room to gather the images".to_string(),
        Answer::ProofFailed => "a source did not prove it holds what it sent".to_string(),
        Answer::Malformed => "what was to be published is no image the registry takes, or a tag or the repository's name is none".to_string(),
        Answer::RegistryUnauthorized => "the registry refused the account's credential".to_string(),
        Answer::Denied => "the registry does not let the account write to that repository: it is not there, or is another account's".to_string(),
        Answer::Error(error) => error.0.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authorizers_refusal_is_told_from_the_registrys() {
        assert_eq!(ended(Answer::Unauthorized), Err("this tool is not authorized to publish images".to_string()));
        assert_eq!(ended(Answer::UnauthorizedWithMessage("not today".to_string())), Err("this tool is not authorized to publish images: not today".to_string()));
        assert!(ended(Answer::UnauthorizedWithError(diverge_sdk::shared::error::Error(json!("down")))).expect_err("undecided").contains("could not be decided"));
        assert_eq!(ended(Answer::RegistryUnauthorized), Err("the registry refused the account's credential".to_string()));
        assert_eq!(justification("ronald/notes"), "To publish an image to `ronald/notes` at registry.diverge.network, for `publish_image`.");
    }
}
