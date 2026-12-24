//! The tools, each one request of the registry.
//!
//! Three kinds, by whose credential a request carries:
//!
//! 1. **A read** carries none, and reads what anyone may: a public
//!    repository, its tags, its images and what each says of itself.
//! 2. **A change to a namespace** is made as the account whose
//!    username the namespace is: its repositories, their tags and
//!    manifests, their publishers.
//! 3. **A star** is given as the account a caller names by its
//!    username.
//!
//! Where the credential comes from is [`auth`](crate::auth)'s.

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{self, Credential};
use crate::registry::{self, ask, named};
use crate::state::Shared;

/// What a list of repositories is ordered by: the highest first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    /// The newest made first.
    Created,
    /// The last pushed to first.
    #[default]
    Updated,
    /// The most starred first.
    Stars,
    /// The most pulled first.
    Pulls,
}

impl SortBy {
    fn name(self) -> &'static str {
        match self {
            SortBy::Created => "created",
            SortBy::Updated => "updated",
            SortBy::Stars => "stars",
            SortBy::Pulls => "pulls",
        }
    }
}

/// What a repository holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    /// Agents.
    Agent,
    /// Tools.
    Tool,
}

/// `browse_repositories`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Browse {
    /// Which repositories: those of agents, or those of tools.
    #[serde(rename = "type")]
    pub r#type: Type,
    /// The order. Absent, `updated`.
    #[serde(default)]
    pub sort_by: SortBy,
    /// Only the repositories that support this version of Diverge:
    /// those with an image stated as built for exactly it. Absent,
    /// every repository.
    #[serde(default)]
    pub diverge_version: Option<String>,
    /// Which page, from 1, of 10 each. Absent, the first.
    #[serde(default)]
    pub page: Option<u64>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `list_repositories`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct List {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The order. Absent, `updated`.
    #[serde(default)]
    pub sort_by: SortBy,
    /// Only the repositories that support this version of Diverge:
    /// those with an image stated as built for exactly it. Absent,
    /// every repository.
    #[serde(default)]
    pub diverge_version: Option<String>,
    /// Which page, from 1, of 10 each. Absent, the first.
    #[serde(default)]
    pub page: Option<u64>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// A repository, named: the parameters of every tool that takes one
/// and nothing else.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `list_tags`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tags {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// List only the tags after this one, by name. The last tag of one
    /// answer, to have the next page.
    #[serde(default)]
    pub after: Option<String>,
    /// How many to answer at most. Absent, 50.
    #[serde(default)]
    pub count: Option<u64>,
    /// Only the tags that name an image stated as built for this
    /// version of Diverge or a lower one, as `list_manifests` narrows
    /// them. Absent, every tag.
    #[serde(default)]
    pub diverge_version: Option<String>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `get_tag`'s and `delete_tag`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Tag {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The tag, as `1.4` and `latest` are.
    pub tag: String,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `list_manifests`' parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifests {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// Only the images stated as built for this version of Diverge or
    /// a lower one, the highest version first: the first is the one to
    /// run on that version. Absent, every manifest, the newest first.
    #[serde(default)]
    pub diverge_version: Option<String>,
    /// Which page, from 1, of 10 each. Absent, the first.
    #[serde(default)]
    pub page: Option<u64>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// The parameters of the three tools that read what an image says of
/// itself.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Image {
    /// The namespace: an account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// Which image: a tag or a digest. Absent, the repository's own:
    /// the one most recently pushed with a tag.
    #[serde(default)]
    pub reference: Option<String>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `find_digest`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Digest {
    /// A manifest's digest, `sha256:` and 64 hexadecimal characters.
    pub digest: String,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `create_repository`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Create {
    /// The namespace: the username of the account that will own it.
    pub namespace: String,
    /// The repository's name: lowercase letters and digits in runs
    /// joined by `.`, `_`, `__` or `-`.
    pub repository: String,
    /// Whether only its owner may pull it. Absent, `false`: anyone
    /// may, which is what a Diverge provider needs to run its images.
    #[serde(default)]
    pub is_private: bool,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `set_repository_visibility`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Visibility {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// Whether only its owner may pull it.
    pub is_private: bool,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `delete_manifest`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The manifest's digest, as `list_manifests` gives it.
    pub digest: String,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// The GitHub source an image is built from: a repository, and a
/// commit of it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GithubSource {
    /// The GitHub repository, as `owner/name`: a public one.
    pub repository: String,
    /// The commit's whole hash, its 40 hexadecimal digits: one the
    /// repository has.
    pub commit: String,
}

/// `patch_manifest`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchManifest {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The image's digest, as `list_manifests` gives it: the
    /// multi-platform image's, not one platform's.
    pub digest: String,
    /// The version of Diverge the image is built for, as `1.0.3` is:
    /// one Diverge has released. `null` clears what is stated; absent,
    /// it is left as it is.
    #[serde(default, deserialize_with = "present")]
    pub diverge_version: Option<Option<String>>,
    /// The GitHub source the image is built from. `null` clears what is
    /// stated; absent, it is left as it is.
    #[serde(default, deserialize_with = "present")]
    pub github_source: Option<Option<GithubSource>>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// A member given, `null` or not: absent is `None`, and `null` is
/// `Some(None)`.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

/// `add_publisher`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddPublisher {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// GitHub's id of the GitHub repository's owner, a number.
    pub owner_id: u64,
    /// GitHub's id of the GitHub repository, a number.
    pub repository_id: u64,
    /// The GitHub environment a workflow's job must run in to be the
    /// publisher. Absent, a job in any environment, or in none.
    #[serde(default)]
    pub environment: Option<String>,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// `remove_publisher`'s parameters.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemovePublisher {
    /// The namespace: the owning account's username.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The publisher's `id`, as `list_publishers` gives it.
    pub id: String,
    /// The account to act as: its username, or the account as the
    /// identity tool names it, `<issuer>.<id>`. Absent: for a read,
    /// nobody, which reads what is public; for a change to a
    /// namespace, the account whose username the namespace is.
    #[serde(default)]
    pub account: Option<String>,
}

/// The parameters of the three tools of a star.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Star {
    /// The namespace of the repository.
    pub namespace: String,
    /// The repository's name there.
    pub repository: String,
    /// The account the star is of: its username, or the account as
    /// the identity tool names it, `<issuer>.<id>`.
    pub account: String,
}

/// The credential a read carries: the account's where one is named,
/// and none where none is.
async fn reader(state: &Shared, account: Option<&str>) -> Result<Option<Credential>, String> {
    match account {
        Some(account) => Ok(Some(auth::of(state, account).await?)),
        None => Ok(None),
    }
}

/// The credential a change to `namespace` carries: the account's
/// where one is named, and otherwise the account whose username the
/// namespace is.
async fn owner(state: &Shared, account: Option<&str>, namespace: &str) -> Result<Credential, String> {
    auth::of(state, account.unwrap_or(namespace)).await
}

/// A repository's two names, checked, or why they are refused.
fn repository<'a>(namespace: &'a str, repository: &'a str) -> Result<(&'a str, &'a str), String> {
    if !named(namespace) {
        return Err(format!("`namespace` is an account's username, and {namespace:?} is not one"));
    }
    if !named(repository) {
        return Err(format!("`repository` is a repository's name, and {repository:?} is not one"));
    }
    Ok((namespace, repository))
}

/// A page's number, from 1.
fn page(page: Option<u64>) -> Result<u64, String> {
    match page {
        Some(0) => Err("`page` is from 1".to_string()),
        page => Ok(page.unwrap_or(1)),
    }
}

/// The query of a list of repositories: its order, its page, and the
/// version of Diverge it is narrowed to, where one is.
fn listed(sort_by: SortBy, page: u64, diverge_version: Option<&str>) -> Vec<(&'static str, String)> {
    let mut query = vec![("sort_by", sort_by.name().to_string()), ("page", page.to_string())];
    if let Some(version) = diverge_version {
        query.push(("diverge_version", version.to_string()));
    }
    query
}

/// `browse_repositories`: every namespace's public repositories of
/// one type.
pub async fn browse(state: &Shared, parameters: Browse) -> Result<Value, String> {
    let number = page(parameters.page)?;
    let kind = match parameters.r#type {
        Type::Agent => "agent",
        Type::Tool => "tool",
    };
    let mut query = vec![("type", kind.to_string())];
    query.extend(listed(parameters.sort_by, number, parameters.diverge_version.as_deref()));
    let reader = reader(state, parameters.account.as_deref()).await?;
    let answered = ask(&state.http, Method::GET, &["repositories"], &query, None, reader.as_ref()).await?;
    Ok(registry::page("repositories", number, &answered.json()?))
}

/// `list_repositories`: a namespace's public repositories.
pub async fn list(state: &Shared, parameters: List) -> Result<Value, String> {
    let number = page(parameters.page)?;
    if !named(&parameters.namespace) {
        return Err(format!("`namespace` is an account's username, and {:?} is not one", parameters.namespace));
    }
    let query = listed(parameters.sort_by, number, parameters.diverge_version.as_deref());
    let reader = reader(state, parameters.account.as_deref()).await?;
    let answered = ask(&state.http, Method::GET, &["namespaces", &parameters.namespace, "repositories"], &query, None, reader.as_ref()).await?;
    Ok(registry::page("repositories", number, &answered.json()?))
}

/// `get_repository`: one repository.
pub async fn get(state: &Shared, parameters: Repository) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let reader = reader(state, parameters.account.as_deref()).await?;
    ask(&state.http, Method::GET, &["namespaces", namespace, "repositories", name], &[], None, reader.as_ref()).await?.json()
}

/// `list_tags`: a repository's tags, by name, without regard to case:
/// at most `count`, after `after`, and whether there are more.
pub async fn tags(state: &Shared, parameters: Tags) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let count = match parameters.count {
        Some(0) => return Err("`count` is how many to answer at most, and is at least 1".to_string()),
        count => count.unwrap_or(50).min(1000),
    };
    let reader = reader(state, parameters.account.as_deref()).await?;
    if let Some(version) = &parameters.diverge_version {
        let tags = built_for(state, namespace, name, version, reader.as_ref()).await?;
        let (tags, more_after) = after(tags, parameters.after.as_deref(), count);
        return Ok(json!({ "tags": tags, "more_after": more_after }));
    }
    // One more than was asked for is asked of the registry, to say
    // whether there are more.
    let mut query = vec![("n", (count + 1).to_string())];
    if let Some(after) = &parameters.after {
        query.push(("last", after.clone()));
    }
    let answered = ask(&state.http, Method::GET, &["v2", namespace, name, "tags", "list"], &query, None, reader.as_ref()).await?.json()?;
    let mut tags = answered.get("tags").and_then(Value::as_array).cloned().unwrap_or_default();
    let more_after = tags.len() as u64 > count;
    tags.truncate(count as usize);
    Ok(json!({ "tags": tags, "more_after": more_after }))
}

/// The tags of every image of a repository stated as built for
/// `version` or a lower one. The registry narrows its list of images,
/// and not its list of tags, so every page of the images so narrowed
/// is read: one request for each 10.
async fn built_for(state: &Shared, namespace: &str, name: &str, version: &str, reader: Option<&Credential>) -> Result<Vec<String>, String> {
    let mut tags = Vec::new();
    let mut number = 1u64;
    loop {
        let query = [("page", number.to_string()), ("diverge_version", version.to_string())];
        let answered = ask(&state.http, Method::GET, &["namespaces", namespace, "repositories", name, "manifests"], &query, None, reader).await?.json()?;
        let (found, more, total) = tagged(&answered);
        tags.extend(found);
        // The count bounds the pages, whatever `next` says.
        if !more || number * 10 >= total {
            return Ok(tags);
        }
        number += 1;
    }
}

/// What a page of images names: the tags of its images, whether there
/// is a page after it, and how many images there are in all.
fn tagged(answered: &Value) -> (Vec<String>, bool, u64) {
    let tags = answered
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|manifest| manifest.get("tags").and_then(Value::as_array))
        .flatten()
        .filter_map(|tag| tag.as_str().map(str::to_string))
        .collect();
    let more = answered.get("next").is_some_and(|next| !next.is_null());
    let total = answered.get("count").and_then(Value::as_u64).unwrap_or(0);
    (tags, more, total)
}

/// `tags` as the registry lists a repository's own, by name without
/// regard to case: those after `after`, at most `count`, and whether
/// there are more.
fn after(mut tags: Vec<String>, after: Option<&str>, count: u64) -> (Vec<String>, bool) {
    let key = |tag: &str| (tag.to_lowercase(), tag.to_string());
    tags.sort_by_key(|tag| key(tag));
    tags.dedup();
    if let Some(after) = after {
        let after = key(after);
        tags.retain(|tag| key(tag) > after);
    }
    let more = tags.len() as u64 > count;
    tags.truncate(count as usize);
    (tags, more)
}

/// `get_tag`: one tag, and the image it names.
pub async fn tag(state: &Shared, parameters: Tag) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    if !named(&parameters.tag) {
        return Err(format!("`tag` is a tag, and {:?} is not one", parameters.tag));
    }
    let reader = reader(state, parameters.account.as_deref()).await?;
    ask(&state.http, Method::GET, &["namespaces", namespace, "repositories", name, "tags", &parameters.tag], &[], None, reader.as_ref()).await?.json()
}

/// `list_manifests`: a repository's images.
pub async fn manifests(state: &Shared, parameters: Manifests) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let number = page(parameters.page)?;
    let mut query = vec![("page", number.to_string())];
    if let Some(version) = &parameters.diverge_version {
        query.push(("diverge_version", version.clone()));
    }
    let reader = reader(state, parameters.account.as_deref()).await?;
    let answered = ask(&state.http, Method::GET, &["namespaces", namespace, "repositories", name, "manifests"], &query, None, reader.as_ref()).await?;
    Ok(registry::page("manifests", number, &answered.json()?))
}

/// One of the three things an image says of itself, asked for.
async fn said(state: &Shared, parameters: &Image, what: &str) -> Result<registry::Answered, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let mut segments = vec!["namespaces", namespace, "repositories", name, what];
    if let Some(reference) = &parameters.reference {
        if !named(reference) {
            return Err(format!("`reference` is a tag or a digest, and {reference:?} is neither"));
        }
        segments.push(reference);
    }
    let reader = reader(state, parameters.account.as_deref()).await?;
    ask(&state.http, Method::GET, &segments, &[], None, reader.as_ref()).await
}

/// `get_image`: what an image says of itself.
pub async fn image(state: &Shared, parameters: Image) -> Result<Value, String> {
    said(state, &parameters, "info").await?.json()
}

/// `get_image_readme`: the body of an image's `DIVERGE.md`.
pub async fn readme(state: &Shared, parameters: Image) -> Result<Value, String> {
    Ok(Value::String(said(state, &parameters, "readme").await?.text()))
}

/// `get_image_schema`: the JSON Schema of an image's arguments.
pub async fn schema(state: &Shared, parameters: Image) -> Result<Value, String> {
    Ok(json!({ "schema": said(state, &parameters, "schema").await?.json()? }))
}

/// `find_digest`: where a digest is.
pub async fn digest(state: &Shared, parameters: Digest) -> Result<Value, String> {
    if !named(&parameters.digest) {
        return Err(format!("`digest` is a manifest's digest, and {:?} is not one", parameters.digest));
    }
    let reader = reader(state, parameters.account.as_deref()).await?;
    ask(&state.http, Method::GET, &["digests", &parameters.digest], &[], None, reader.as_ref()).await?.json()
}

/// `create_repository`: a repository, made.
pub async fn create(state: &Shared, parameters: Create) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::POST, &["namespaces", namespace, "repositories"], &[], Some(&json!({ "name": name, "is_private": parameters.is_private })), Some(&credential)).await?.json()
}

/// `set_repository_visibility`: a repository made private, or public.
pub async fn visibility(state: &Shared, parameters: Visibility) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::PATCH, &["namespaces", namespace, "repositories", name], &[], Some(&json!({ "is_private": parameters.is_private })), Some(&credential)).await?.json()
}

/// `delete_repository`: a repository, deleted.
pub async fn delete(state: &Shared, parameters: Repository) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::DELETE, &["namespaces", namespace, "repositories", name], &[], None, Some(&credential)).await?;
    Ok(json!({ "deleted": true }))
}

/// A tag, or a manifest, removed from a repository.
async fn remove(state: &Shared, account: Option<&str>, namespace: &str, name: &str, reference: &str) -> Result<Value, String> {
    let (namespace, name) = repository(namespace, name)?;
    if !named(reference) {
        return Err(format!("{reference:?} is no tag and no digest"));
    }
    let credential = owner(state, account, namespace).await?;
    ask(&state.http, Method::DELETE, &["v2", namespace, name, "manifests", reference], &[], None, Some(&credential)).await?;
    Ok(json!({ "deleted": true }))
}

/// `delete_tag`: a tag, removed. The image it named stays.
pub async fn delete_tag(state: &Shared, parameters: Tag) -> Result<Value, String> {
    if parameters.tag.contains(':') {
        return Err(format!("`tag` is a tag, and {:?} is a digest: `delete_manifest` removes an image", parameters.tag));
    }
    remove(state, parameters.account.as_deref(), &parameters.namespace, &parameters.repository, &parameters.tag).await
}

/// `delete_manifest`: an image, removed, with the tags that name it.
pub async fn delete_manifest(state: &Shared, parameters: Manifest) -> Result<Value, String> {
    if !parameters.digest.contains(':') {
        return Err(format!("`digest` is a digest, as `sha256:…` is, and {:?} is not: `delete_tag` removes a tag", parameters.digest));
    }
    remove(state, parameters.account.as_deref(), &parameters.namespace, &parameters.repository, &parameters.digest).await
}

/// `patch_manifest`: the version of Diverge an image is built for, and
/// the GitHub source it is built from, each stated, cleared or left as
/// it is.
pub async fn patch_manifest(state: &Shared, parameters: PatchManifest) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    if !named(&parameters.digest) || !parameters.digest.contains(':') {
        return Err(format!("`digest` is a digest, as `sha256:…` is, and {:?} is not", parameters.digest));
    }
    let body = patched(&parameters)?;
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::PATCH, &["namespaces", namespace, "repositories", name, "manifests", &parameters.digest], &[], Some(&body), Some(&credential)).await?.json()
}

/// What a patch of a manifest sends: each member given, and none that
/// is not, so that one left out is left as it is.
fn patched(parameters: &PatchManifest) -> Result<Value, String> {
    let mut body = serde_json::Map::new();
    if let Some(version) = &parameters.diverge_version {
        body.insert("diverge_version".to_string(), json!(version));
    }
    if let Some(source) = &parameters.github_source {
        let source = source.as_ref().map(sourced).transpose()?;
        body.insert("github_source".to_string(), json!(source));
    }
    if body.is_empty() {
        return Err("give `diverge_version`, `github_source` or both: with neither, nothing is changed".to_string());
    }
    Ok(Value::Object(body))
}

/// A GitHub source as the registry takes it, its commit in lower case,
/// or why it is refused. Whether GitHub has it is the registry's to ask.
fn sourced(source: &GithubSource) -> Result<GithubSource, String> {
    let wrong = || format!("`github_source.repository` is a GitHub repository, as `owner/name`, and {:?} is not one", source.repository);
    let (account, name) = source.repository.split_once('/').ok_or_else(wrong)?;
    let account_is = (1..=39).contains(&account.len()) && account.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !account.starts_with('-') && !account.ends_with('-');
    let name_is = (1..=100).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) && name != "." && name != "..";
    if !account_is || !name_is {
        return Err(wrong());
    }
    if source.commit.len() != 40 || !source.commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("`github_source.commit` is a commit's whole hash, its 40 hexadecimal digits, and {:?} is not one", source.commit));
    }
    Ok(GithubSource { repository: source.repository.clone(), commit: source.commit.to_ascii_lowercase() })
}

/// `list_publishers`: who else may push to a repository.
pub async fn publishers(state: &Shared, parameters: Repository) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::GET, &["namespaces", namespace, "repositories", name, "publishers"], &[], None, Some(&credential)).await?.json()
}

/// `add_publisher`: a GitHub repository, named as a publisher.
pub async fn add_publisher(state: &Shared, parameters: AddPublisher) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    if parameters.owner_id == 0 || parameters.repository_id == 0 {
        return Err("`owner_id` and `repository_id` are GitHub's ids: numbers above zero".to_string());
    }
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    let mut body = json!({ "kind": "github", "owner_id": parameters.owner_id, "repository_id": parameters.repository_id });
    if let Some(environment) = &parameters.environment {
        body["environment"] = Value::String(environment.clone());
    }
    ask(&state.http, Method::POST, &["namespaces", namespace, "repositories", name, "publishers"], &[], Some(&body), Some(&credential)).await?.json()
}

/// `remove_publisher`: a publisher, removed.
pub async fn remove_publisher(state: &Shared, parameters: RemovePublisher) -> Result<Value, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    if !named(&parameters.id) {
        return Err(format!("`id` is a publisher's id, and {:?} is not one", parameters.id));
    }
    let credential = owner(state, parameters.account.as_deref(), namespace).await?;
    ask(&state.http, Method::DELETE, &["namespaces", namespace, "repositories", name, "publishers", &parameters.id], &[], None, Some(&credential)).await?;
    Ok(json!({ "removed": true }))
}

/// A star, given, removed or asked after, as the account named.
async fn star(state: &Shared, parameters: &Star, method: Method) -> Result<registry::Answered, String> {
    let (namespace, name) = repository(&parameters.namespace, &parameters.repository)?;
    let credential = auth::of(state, &parameters.account).await?;
    ask(&state.http, method, &["repositories", namespace, name, "stars"], &[], None, Some(&credential)).await
}

/// `star_repository`: the account's star, given.
pub async fn star_repository(state: &Shared, parameters: Star) -> Result<Value, String> {
    star(state, &parameters, Method::POST).await?;
    Ok(json!({ "has_starred": true }))
}

/// `unstar_repository`: the account's star, removed.
pub async fn unstar_repository(state: &Shared, parameters: Star) -> Result<Value, String> {
    star(state, &parameters, Method::DELETE).await?;
    Ok(json!({ "has_starred": false }))
}

/// `has_starred`: whether the account starred it.
pub async fn has_starred(state: &Shared, parameters: Star) -> Result<Value, String> {
    star(state, &parameters, Method::GET).await?.json()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_two_names() {
        assert_eq!(repository("ronald", "courier"), Ok(("ronald", "courier")));
        assert!(repository("ronald/x", "courier").is_err());
        assert!(repository("ronald", "").is_err());
    }

    #[test]
    fn a_page_is_from_one() {
        assert_eq!(page(None), Ok(1));
        assert_eq!(page(Some(3)), Ok(3));
        assert!(page(Some(0)).is_err());
    }

    #[test]
    fn the_parameters_are_read() {
        let browse: Browse = serde_json::from_value(json!({ "type": "tool" })).expect("the type alone");
        assert_eq!((browse.r#type, browse.sort_by, browse.page), (Type::Tool, SortBy::Updated, None));
        assert!(serde_json::from_value::<Browse>(json!({ "type": "standalone_tool" })).is_err());
        assert!(serde_json::from_value::<Browse>(json!({})).is_err());
        let create: Create = serde_json::from_value(json!({ "namespace": "ronald", "repository": "courier" })).expect("two names");
        assert!(!create.is_private);
        let patch: PatchManifest = serde_json::from_value(json!({ "namespace": "ronald", "repository": "courier", "digest": "sha256:aa", "diverge_version": null })).expect("a version cleared");
        assert_eq!((patch.diverge_version, patch.github_source), (Some(None), None));
        let patch: PatchManifest = serde_json::from_value(json!({ "namespace": "ronald", "repository": "courier", "digest": "sha256:aa" })).expect("neither, refused later");
        assert_eq!((patch.diverge_version, patch.github_source), (None, None));
        assert!(serde_json::from_value::<PatchManifest>(json!({ "namespace": "ronald", "repository": "courier", "digest": "sha256:aa", "github_source": { "repository": "ronald/courier" } })).is_err());
        let browse: Browse = serde_json::from_value(json!({ "type": "agent", "diverge_version": "1.1.1" })).expect("a version");
        assert_eq!(browse.diverge_version.as_deref(), Some("1.1.1"));
        let list: List = serde_json::from_value(json!({ "namespace": "ronald" })).expect("no version");
        assert_eq!(list.diverge_version, None);
        let tags: Tags = serde_json::from_value(json!({ "namespace": "ronald", "repository": "courier", "diverge_version": "1.1.1" })).expect("a version");
        assert_eq!(tags.diverge_version.as_deref(), Some("1.1.1"));
    }

    #[test]
    fn a_patch_sends_what_is_given_and_nothing_else() {
        let patch = |given: Value| -> PatchManifest {
            let mut parameters = json!({ "namespace": "ronald", "repository": "courier", "digest": "sha256:aa" });
            parameters.as_object_mut().expect("an object").extend(given.as_object().expect("an object").clone());
            serde_json::from_value(parameters).expect("read")
        };
        let commit = "9CD8494D8EB406ADE9B018AE2AB857946877ADE6";
        assert_eq!(patched(&patch(json!({ "diverge_version": "1.1.1" }))), Ok(json!({ "diverge_version": "1.1.1" })));
        assert_eq!(patched(&patch(json!({ "diverge_version": null }))), Ok(json!({ "diverge_version": null })));
        assert_eq!(
            patched(&patch(json!({ "diverge_version": "1.1.1", "github_source": { "repository": "ronald/courier", "commit": commit } }))),
            Ok(json!({ "diverge_version": "1.1.1", "github_source": { "repository": "ronald/courier", "commit": commit.to_ascii_lowercase() } })),
        );
        assert_eq!(patched(&patch(json!({ "github_source": null }))), Ok(json!({ "github_source": null })));
        assert!(patched(&patch(json!({}))).is_err());
    }

    #[test]
    fn a_patch_asks_for_neither_member_and_takes_null_for_each() {
        let schema = serde_json::to_value(schemars::schema_for!(PatchManifest)).expect("a schema");
        assert_eq!(schema["required"], json!(["namespace", "repository", "digest"]));
        for member in ["diverge_version", "github_source"] {
            assert!(schema["properties"][member].to_string().contains("null"), "{member}");
        }
    }

    #[test]
    fn a_github_source_is_refused_where_it_cannot_be_one() {
        let commit = "9cd8494d8eb406ade9b018ae2ab857946877ade6";
        let source = |repository: &str, commit: &str| GithubSource { repository: repository.to_string(), commit: commit.to_string() };
        for repository in ["divergenetwork/Time", "a/.github", "a-b/c_d.e"] {
            assert!(sourced(&source(repository, commit)).is_ok(), "{repository}");
        }
        for repository in ["Time", "-a/b", "a-/b", "a/b/c", "a/..", "a/", "/b", "a b/c"] {
            assert!(sourced(&source(repository, commit)).is_err(), "{repository}");
        }
        for wrong in ["9cd8494", "main", &commit[..39], &format!("{commit}0"), &commit.replace('9', "g")] {
            assert!(sourced(&source("divergenetwork/Time", wrong)).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_list_of_repositories_is_narrowed_to_a_version_where_one_is_given() {
        assert_eq!(listed(SortBy::Stars, 2, None), vec![("sort_by", "stars".to_string()), ("page", "2".to_string())]);
        assert_eq!(listed(SortBy::Updated, 1, Some("1.1.1")), vec![("sort_by", "updated".to_string()), ("page", "1".to_string()), ("diverge_version", "1.1.1".to_string())]);
    }

    #[test]
    fn the_tags_of_a_page_of_images_are_read() {
        let answered = json!({ "count": 12, "next": "https://…?page=2", "previous": null, "results": [{ "digest": "sha256:aa", "tags": ["latest", "1.0.1"] }, { "digest": "sha256:bb", "tags": [] }, { "digest": "sha256:cc" }] });
        assert_eq!(tagged(&answered), (vec!["latest".to_string(), "1.0.1".to_string()], true, 12));
        assert_eq!(tagged(&json!({ "count": 0, "next": null, "results": [] })), (Vec::new(), false, 0));
    }

    #[test]
    fn gathered_tags_are_listed_as_the_registry_lists_its_own() {
        let tags = || ["latest", "1.0.1", "Beta", "1.0.0", "alpha", "1.0.1"].map(str::to_string).to_vec();
        assert_eq!(after(tags(), None, 50), (["1.0.0", "1.0.1", "alpha", "Beta", "latest"].map(str::to_string).to_vec(), false));
        assert_eq!(after(tags(), None, 2), (["1.0.0", "1.0.1"].map(str::to_string).to_vec(), true));
        assert_eq!(after(tags(), Some("1.0.1"), 2), (["alpha", "Beta"].map(str::to_string).to_vec(), true));
        assert_eq!(after(tags(), Some("beta"), 2), (["latest"].map(str::to_string).to_vec(), false));
    }
}
