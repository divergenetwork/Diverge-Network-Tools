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
  "scope": "instance"
}
---
# Registry-Diverge-Network

A tool that lets agents use `registry.diverge.network`: read what it
holds, manage what an account owns there, and publish images to it.

A repository there is `<namespace>/<repository>`. A namespace is an
account's **username**, the one it set at `identity.diverge.network`,
and only that account changes what is in it.

## Not all of it works yet

**What reads the public registry works.** It needs no account.

**What changes anything does not, yet.** Each such tool is here, and
is refused when called: where this tool has an account's credential
from is not decided. They are marked below.

## Arguments

None: `{}`.

## Tools that read

They need no account, and read what anyone may. A private repository
is not there to them.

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

## Tools that change a namespace (not available yet)

Each is done as the account whose username the `namespace` is.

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

## Tools of a star (not available yet)

Each is done as the account a caller names by its `username`.

| tool | what it does |
|---|---|
| `star_repository` | stars a repository |
| `unstar_repository` | removes the star |
| `has_starred` | whether the account starred it |

## What it needs

256 MiB of memory and 256 MiB of disk, and the network: it reaches
`registry.diverge.network`.

Of the daemon, one thing: to publish images, for `publish_image`.
