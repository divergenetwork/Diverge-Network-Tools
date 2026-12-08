---
{
  "type": "tool",
  "name": "registry-diverge-network",
  "description": "The Diverge registry for agents: what it holds read, repositories managed, images published.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments a tool of this image is made with.\n\nOne: the `namespace` whose accounts the tool acts as.",
    "type": "object",
    "properties": {
      "namespace": {
        "description": "The namespace whose accounts this tool acts as: 1 to 64\nletters, digits, `-`, `_` and `.`. It is the namespace of the\nidentity tool this tool has its credentials from: the one made\nwith the same namespace, and no other. An agent that uses this\ntool declares that identity tool as a dependency, with this\nnamespace as its one argument.",
        "type": "string",
        "minLength": 1,
        "maxLength": 64,
        "pattern": "^[A-Za-z0-9._-]+$"
      }
    },
    "additionalProperties": false,
    "required": [
      "namespace"
    ]
  },
  "memory": 134217728,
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

### The identity tool it asks

It asks one identity tool, and only that one: Identity-Diverge-Network
1.0.1, **made with this tool's own namespace**, deployed as a
dependency tool. An identity tool keeps the accounts of one namespace,
and this tool has no name for another's. An agent that is to use an
account here declares the identity tool among its dependencies,
**exactly so**, with this tool's namespace:

```json
{
  "image": {
    "digest": "sha256:0aab7a592838319cf0137439b4aa45bfda7f3d7e166a20d85c03a3f4a2bd3ae5",
    "references": [{ "registry": "registry.diverge.network", "name": "diverge/identity-diverge-network" }]
  },
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": { "namespace": "my-team" }
}
```

The daemon names a dependency tool by the hash of its template, and
this tool asks for that one hash: for the namespace `my-team`, it is
`f49a0e15b75f104735f30096aba240373d0c96cbaa263fcdbccad475ad60c69b`.
A template that differs in anything but its `references`, in an extra
byte of memory, in a mount, or in its namespace, is another tool to
the daemon, and this tool does not find it.

For a credential to be had, three things are true: some agent on the
daemon declares the identity tool so; the account is one the identity
tool keeps; and the daemon lets this tool use the identity tool's API,
which is the one grant it asks for beside publishing.

A read as nobody needs none of that.

## Arguments

```json
{ "namespace": "my-team" }
```

- **`namespace`:** whose accounts this tool acts as. Required: 1 to 64
  letters, digits, `-`, `_` and `.`. It is the namespace of
  [the identity tool it asks](#the-identity-tool-it-asks): the one
  made with the same namespace, and no other.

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

128 MiB of memory and 256 MiB of disk, and the network: it reaches
`registry.diverge.network`.

Of the daemon, two things:

- **To use the API of the identity tool of its own namespace**, and no
  other tool's: `api` over that one dependency tool.
- **To publish images**, for `publish_image`.

A credential had of the identity tool is kept in memory for a minute
at most, and never past the token's own expiry. It is never answered
to a caller, and never written anywhere.
