---
{
  "type": "tool",
  "name": "registry-diverge-network",
  "description": "The Diverge registry for agents: what it holds read, repositories managed, images published.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments a tool of this image is made with.\n\nNone. `{}` is the one value.",
    "type": "object",
    "additionalProperties": false
  },
  "memory": 268435456,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "template"
}
---
# Registry-Diverge-Network

A tool that lets agents use `registry.diverge.network`: read what it
holds, manage what an account owns there, and publish images to it.

A repository there is `<namespace>/<repository>`. A namespace is an
account's **username**, the one it set at `identity.diverge.network`,
and only that account changes what is in it.

## Accounts, and where their credentials come from

The registry takes an account's own sign-in, and this tool keeps no
account. The **identity tool**, Identity-Diverge-Network, does. This
tool asks it for an account's token, through the daemon, when a
request needs one.

Every tool here takes an `account`: the account to act as, by its
username, as `ronald` is, or as the identity tool's `list_accounts`
names it, as `github.12345` is.

- **A read** with no `account` is made as nobody, and reads what
  anyone may. With one, it reads that account's private repositories
  too.
- **A change to a namespace** with no `account` is made as the account
  whose username the namespace is. One may be named all the same.
- **A star** always names its account.

**Not working yet: everything that needs a credential.** This build
does not know the identity tool it would ask: where that goes is a
placeholder. So a read as nobody works, and every call that names an
`account`, or changes anything, is refused, saying so.

For it to work, three things are true: the identity tool is deployed
as a dependency tool on the daemon, which an agent declaring it does;
the account is one it keeps; and the daemon lets this tool use its
API.

## Arguments

None: `{}`.

## Tools that read

With no `account` they need none, and read what anyone may.

| tool | what it answers |
|---|---|
| `browse_repositories` | every namespace's repositories of one type, `agent` or `tool` |
| `list_repositories` | one namespace's repositories |
| `get_repository` | one repository |
| `list_tags` | a repository's tags |
| `get_tag` | one tag, and the digest it names |
| `list_manifests` | a repository's images, or those built for a version of Diverge |
| `get_image` | what an image says of itself: its type, its name, what it needs |
| `get_image_readme` | an image's readme |
| `get_image_schema` | the JSON Schema of an image's arguments |
| `find_digest` | which public repositories hold an image, by its digest |

A list of repositories or of manifests is the registry's own page of
10: `page` says which, from 1, and the answer says `count`, how many
there are in all, and `more_before` and `more_after`. Repositories are
ordered by `sort_by`: `created`, `updated`, `stars` or `pulls`, the
highest first. `list_tags` is by name, with `count` and `after`.

The three that read an image take a `reference`, a tag or a digest.
Absent, they read the repository's own image: the one most recently
pushed with a tag.

## Tools that change a namespace

Each is done as the account whose username the `namespace` is, or as
`account` where one is named.

| tool | what it does |
|---|---|
| `create_repository` | makes a repository, public unless `is_private` |
| `set_repository_visibility` | makes one private, or public |
| `delete_repository` | deletes one, for good |
| `delete_tag` | removes a tag; the image it named stays |
| `delete_manifest` | removes an image, with the tags that name it |
| `set_diverge_version` | states the version of Diverge an image is built for |
| `list_publishers` | who else may push to a repository |
| `add_publisher` | names a GitHub repository whose workflows may push to it |
| `remove_publisher` | removes a publisher |
| `publish_image` | publishes images from the daemon's Stores to a repository |

`publish_image` is the one that asks the daemon: the daemon gathers
the images from wherever they are, merges several into one, and has a
provider push the result. The repository is there already.

## Tools of a star

Each is done as the `account` named.

| tool | what it does |
|---|---|
| `star_repository` | stars a repository |
| `unstar_repository` | removes the star |
| `has_starred` | whether the account starred it |

## How it is run

It is `lazy`, and its scope is `template`: declared as a dependency,
there is one of it for every agent that declares it, from any agent
template. It keeps nothing of any one agent's.

## What it needs

256 MiB of memory and 256 MiB of disk, and the network: it reaches
`registry.diverge.network`.

Of the daemon, two things:

- **To use the identity tool's API**, and no other tool's: `api` over
  that one dependency tool.
- **To publish images**, for `publish_image`.

A credential had of the identity tool is kept in memory for a minute
at most, and never past the token's own expiry. It is never answered
to a caller, and never written anywhere.
