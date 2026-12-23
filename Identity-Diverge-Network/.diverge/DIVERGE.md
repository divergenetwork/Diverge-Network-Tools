---
{
  "type": "tool",
  "name": "identity-diverge-network",
  "description": "Accounts at identity.diverge.network, and the identities they own, for agents.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "Whose accounts the tool keeps. The accounts themselves are signed\nin through the tool, and are no argument.",
    "type": "object",
    "properties": {
      "namespace": {
        "description": "A name for the set of accounts this tool keeps: 1 to 64\nletters, digits, `-`, `_` and `.`. Tools made with the same\nnamespace keep the same accounts, and tools made with another\nkeep none of them. A registry tool that is to use these accounts\nis made with the same namespace.",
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
  "scope": "template",
  "api": true
}
---
# Identity-Diverge-Network

Lets an agent manage accounts and identities at
`identity.diverge.network`.

It keeps **accounts**: GitHub and Google accounts, each signed in by a
person the tool asks. With an account it adds **identities** to the
civilization: subjects of `identity.diverge.network`, signed in on the
civilization's host, which the civilization and what it runs can then be.

## Before you start

A provider that reaches GitHub, Google and `identity.diverge.network`.

## Setting it up

Choose a namespace, make the tool's template, and give it to each
agent that is to have it:

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/identity-diverge-network"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"namespace": "my-team"}
}'
# {"created":"<tool template id>"}
diverge run agents edit '{"agent":{"name":"<agent>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

- **`namespace`** is a name you choose for the set of accounts this
  tool keeps: 1 to 64 letters, digits, `-`, `_` and `.`. It is
  required.
- **Agents given the same template share one tool, and its
  accounts.** A tool made with another namespace keeps none of them.
- **Whoever may call this tool may use every account it keeps.** Give
  it only to agents you would trust with those accounts.

## What an agent does with it

An agent sees each tool as `identity-diverge-network_<name>`.

| tool | what it does |
|---|---|
| `list_accounts` | the accounts the tool keeps |
| `add_account` | has a person sign a GitHub or a Google account in, and keeps it |
| `remove_account` | forgets an account |
| `set_account_username` | sets an account's username, once and for good |
| `list_identities` | the identities an account owns, and whether each is on the civilization |
| `add_identity` | signs an identity of an account's in on the civilization's host |
| `list_refresh_tokens` | where one identity is signed in |
| `delete_refresh_token` | ends one sign-in of an identity |

- **Adding an account takes a person.** The tool puts a request, to
  whomever the agent names or to everyone it may ask, with the page to
  open and the code to enter. You see it in the Diverge viewer, or
  with `diverge run requests list`. The code is good for about
  fifteen minutes at GitHub and thirty at Google. The request takes no
  answer: signing in is the answer, and the request stays until you
  have signed in or the code runs out.
- **Whoever enters the code signs in their own account.** The request
  names no account.
- **A username is permanent.** It is the first part of every identity
  of the account, and its namespace at the registry. It is set once,
  and never changed or given up. An agent with this tool can set it:
  say which one you want before it does.
- **Adding an identity takes nobody.** The tool approves it as the
  account. The identity is `<username>.<name>`.
- **Ending a sign-in can sign the civilization out.** An identity's sign-in
  on the civilization's host is the civilization's own use of it. It cannot be
  undone: the identity is added again.
- **No tool shows a token.**

## What it is allowed to do

- **Put a request to any account, agent or tool**, which is how it
  asks a person to sign in.
- **Sign identities in on the civilization's host**, new ones and ones
  already there, and **list them**.

It has an API, which answers an account's token to another tool. The
registry tool, Registry-Diverge-Network, uses it by itself, and there
is nothing in it for you to call.

**A token is the account.** Whoever the civilization lets use this tool's API
can act as every account it keeps, at `identity.diverge.network` and
at the registry. Grant `api` over this tool narrowly. A request
through a public URL is always refused.

## What it keeps

Each account, with its sign-in, until the tool's template is deleted.

A new release of this image starts with no accounts: they are signed
in again.

## If it does not work

| what the agent is told | why | what to do |
|---|---|---|
| The request would go to nobody | Nobody the agent named can be asked | Name an account that exists, or leave `recipients` out |
| Nobody signed in in time | The request was not seen, or the code ran out | Watch for the request, and have the agent add the account again |
| The account is signed out at its issuer | GitHub or Google no longer accepts its sign-in | Add the account again |
| The username is refused | The account has one already, or another account has that one | An account keeps the one it has; otherwise choose another |
| The account owns no identity | It has no username yet | Set one first |

Source: [github.com/divergenetwork/Diverge-Network-Tools](https://github.com/divergenetwork/Diverge-Network-Tools), in the folder [`Identity-Diverge-Network`](https://github.com/divergenetwork/Diverge-Network-Tools/tree/main/Identity-Diverge-Network).
