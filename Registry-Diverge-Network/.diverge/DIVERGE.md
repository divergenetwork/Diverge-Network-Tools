---
{
  "type": "tool",
  "name": "registry-diverge-network",
  "description": "The Diverge registry for agents: what it holds read, repositories managed, images published.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "Whose accounts the tool acts as.",
    "type": "object",
    "properties": {
      "identity_diverge_network": {
        "description": "The Identity-Diverge-Network tool whose accounts this tool acts\nas, by its tool template's id. Left out, the tool acts as no\naccount: it only reads what is public.",
        "type": [
          "string",
          "null"
        ],
        "minLength": 64,
        "maxLength": 64,
        "pattern": "^[0-9a-f]{64}$"
      }
    },
    "additionalProperties": false
  },
  "memory": 134217728,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "template"
}
---
# Registry-Diverge-Network

Lets an agent use `registry.diverge.network`: read what it holds,
manage what an account owns there, and publish images to it.

A repository there is `<namespace>/<repository>`. A namespace is an
account's username, the one it set at `identity.diverge.network`, and
only that account changes what is in it.

## Before you start

- **Reading what is public needs nothing.**
- **Anything done as an account needs the identity tool**,
  [Identity-Diverge-Network](https://diverge.network/registry/diverge/identity-diverge-network),
  with that account signed in. This tool keeps no account of its own.
- **A provider that reaches `registry.diverge.network`.**

## Setting it up

Make a tool template, and attach it to each agent that is to have it,
or list it in the `tools` of an agent template:

```json
{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/registry-diverge-network"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"identity_diverge_network": "<the identity tool's template id>"},
  "authorizer": "admin"
}
```

- **`identity_diverge_network`** is the one argument: the identity tool
  whose accounts this tool acts as, by its tool template's id. Some
  agent must have that tool. It uses no other. The identity tool's image,
  version 1.0.8, is `sha256:a7469a240153dc8ac7006fe4caa0502507da3709b587e018b1aa8fabc278d78f`,
  at `registry.diverge.network` as `diverge/identity-diverge-network`.
- **Leave it out, as `"arguments": {}`, for an agent that only reads.**
  The agent then has the reading tools alone, and sees only what is
  public.
- **Another identity template needs another template of this tool**,
  one of a new release of the identity tool included.
- **`authorizer`** must allow what the tool asks for: see
  [What it is allowed to do](#what-it-is-allowed-to-do).

## What an agent does with it

An agent sees each tool as `registry-diverge-network_<name>`.

With or without an identity tool:

| reading | |
|---|---|
| `browse_repositories` | every namespace's repositories of one type, `agent` or `tool`, or those of them that support a version of Diverge |
| `list_repositories` | one namespace's repositories, or those that support a version of Diverge |
| `get_repository` | one repository |
| `list_tags`, `get_tag` | a repository's tags, or those of its images built for a version of Diverge; or one tag and the digest it names |
| `list_manifests` | a repository's images, or those built for a version of Diverge |
| `get_image`, `get_image_readme`, `get_image_schema` | what an image says of itself, its readme, and the schema of its arguments |
| `find_digest` | which public repositories hold an image, by its digest |

Only with an identity tool:

| changing a namespace | |
|---|---|
| `create_repository` | makes a repository, public unless it says otherwise |
| `set_repository_visibility` | makes one private, or public |
| `delete_repository` | deletes one, for good |
| `delete_tag` | removes a tag; the image it named stays |
| `delete_manifest` | removes an image, with the tags that name it |
| `patch_manifest` | states the version of Diverge an image is built for, the GitHub source it is built from, or both |
| `list_publishers`, `add_publisher`, `remove_publisher` | which GitHub repositories' workflows may push to a repository |
| `publish_image` | publishes images from the civilization's providers to a repository |

| stars | |
|---|---|
| `star_repository`, `unstar_repository`, `has_starred` | stars a repository as an account, removes the star, or says whether it has one |

- **An account is named by its username**, as `ronald`, or as the
  identity tool lists it, as `github.12345`.
- **A read with no account is made as nobody.** With one, it reads
  that account's private repositories too. That needs an identity tool.
- **A change to a namespace is made as the account whose username the
  namespace is**, unless the agent names another.
- **A deletion cannot be undone.**

## What it is allowed to do

What its template's `authorizer` allows. It makes two requests, both
only with an identity tool, and gives a justification with each:

| request | what for |
|---|---|
| `tools/api`, of the identity tool it names | to act as an account, for up to a minute at a time |
| `images/publish` | to publish images from any provider the civilization has, for `publish_image` |

`"admin"` allows both, and everything else on your civilization. To
allow it only these, name an authorizer tool of yours that does. With
`"none"` it only reads what is public.

An account's token is used for up to a minute before the authorizer is
asked for it again, whatever the agent does with it in that time.

An agent with this tool can do at the registry whatever the identity
tool's accounts can: make and delete repositories, publish images,
name publishers. Give it only to agents you would trust with that.

## What it keeps

Nothing. An account's token is held in memory for a minute at most,
and is never shown to the agent.

## If it does not work

| what the agent is told | why | what to do |
|---|---|---|
| "this tool is not authorized" | Its `authorizer` refused what it asked for, and what it said follows | Have the authorizer allow it, if you mean to |
| "the civilization has no identity tool to ask" | No agent has the tool the template names | Give an agent the identity tool, and name that tool's template |
| "this tool was made with no identity tool" | Its template leaves `identity_diverge_network` out | Make a template that names one, if the agent is to act as an account |
| "the identity tool has no credential for the account" | That account is not signed in at the identity tool, or was signed out | Have an agent with the identity tool add the account |
| The registry refuses a change | The account does not own that namespace | Act as the account whose username the namespace is |

Source: [github.com/divergenetwork/Diverge-Network-Tools](https://github.com/divergenetwork/Diverge-Network-Tools), in the folder [`Registry-Diverge-Network`](https://github.com/divergenetwork/Diverge-Network-Tools/tree/main/Registry-Diverge-Network).
