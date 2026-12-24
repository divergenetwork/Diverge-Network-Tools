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
      "namespace": {
        "description": "The namespace of the identity tool this tool has its accounts\nfrom: 1 to 64 letters, digits, `-`, `_` and `.`. It acts as the\naccounts the identity tool made with the same namespace keeps,\nand no other's.",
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

Lets an agent use `registry.diverge.network`: read what it holds,
manage what an account owns there, and publish images to it.

A repository there is `<namespace>/<repository>`. A namespace is an
account's username, the one it set at `identity.diverge.network`, and
only that account changes what is in it.

## Before you start

- **Reading needs nothing.** An agent reads what anyone may with this
  tool alone.
- **Anything done as an account needs the identity tool**,
  Identity-Diverge-Network, with that account signed in. This tool
  keeps no account of its own.
- **A provider that reaches `registry.diverge.network`.**

## Setting it up

### 1. Give the agent this tool

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/registry-diverge-network"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"namespace": "my-team"}
}'
# {"created":"<tool template id>"}
diverge run agents edit '{"agent":{"name":"<agent>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

`namespace` is the one argument, and it is required: the namespace of
the identity tool whose accounts this tool acts as. It is 1 to 64
letters, digits, `-`, `_` and `.`.

### 2. Give an agent the identity tool, of the same namespace

Skip this for an agent that only reads.

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:137a5e291dfdc2f4984b7a950bae6c912d6f2d515d2bf837ae35cce23babdcec",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/identity-diverge-network"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"namespace": "my-team"}
}'
# {"created":"<identity tool template id>"}
diverge run agents edit '{"agent":{"name":"<agent>"},"patch":[{"op":"add","path":"/tools/<identity tool template id>","value":{}}]}'
```

- **Copy the template as it is**, with the same `namespace` as step 1,
  and add nothing. This tool finds its identity tool by that
  template: one that differs is another tool, which it does not find.
- **Some agent must have it.** Give it to the same agent, and that
  agent can also sign accounts in, as the identity tool's page says.

## What an agent does with it

An agent sees each tool as `registry-diverge-network_<name>`.

| reading | |
|---|---|
| `browse_repositories` | every namespace's repositories of one type, `agent` or `tool`, or those of them that support a version of Diverge |
| `list_repositories` | one namespace's repositories, or those that support a version of Diverge |
| `get_repository` | one repository |
| `list_tags`, `get_tag` | a repository's tags, or those of its images built for a version of Diverge; or one tag and the digest it names |
| `list_manifests` | a repository's images, or those built for a version of Diverge |
| `get_image`, `get_image_readme`, `get_image_schema` | what an image says of itself, its readme, and the schema of its arguments |
| `find_digest` | which public repositories hold an image, by its digest |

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
  that account's private repositories too.
- **A change to a namespace is made as the account whose username the
  namespace is**, unless the agent names another.
- **A deletion cannot be undone.**

## What it is allowed to do

- **Use the API of the identity tool of its namespace**, and no other
  tool's. That is how it acts as an account.
- **Publish images** from any provider the civilization has.

An agent with this tool can do at the registry whatever the accounts
of its namespace can: make and delete repositories, publish images,
name publishers. Give it only to agents you would trust with that.

## What it keeps

Nothing. An account's token is held in memory for a minute at most,
and is never shown to the agent.

## If it does not work

| what the agent is told | why | what to do |
|---|---|---|
| "the civilization has no identity tool to ask" | No agent has the identity tool from the template in step 2 | Do step 2, exactly as written, with the same namespace |
| "the identity tool has no credential for the account" | That account is not signed in at the identity tool, or was signed out | Have an agent with the identity tool add the account |
| The registry refuses a change | The account does not own that namespace | Act as the account whose username the namespace is |

Source: [github.com/divergenetwork/Diverge-Network-Tools](https://github.com/divergenetwork/Diverge-Network-Tools), in the folder [`Registry-Diverge-Network`](https://github.com/divergenetwork/Diverge-Network-Tools/tree/main/Registry-Diverge-Network).
