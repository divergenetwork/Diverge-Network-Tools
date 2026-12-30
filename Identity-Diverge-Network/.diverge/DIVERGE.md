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
        "description": "A name for the set of accounts this tool keeps: 1 to 64\nletters, digits, `-`, `_` and `.`. The accounts are the\ntemplate's: one that differs from it in anything, this\nincluded, keeps accounts of its own.",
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

Make a tool template, and attach it to each agent that is to have it,
or list it in the `tools` of an agent template:

```json
{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/identity-diverge-network"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"namespace": "my-team"},
  "authorizer": "admin"
}
```

- **`namespace`** is the one argument, and it is required: a name you
  choose for the set of accounts this tool keeps, 1 to 64 letters,
  digits, `-`, `_` and `.`.
- **`authorizer`** must allow what the tool asks for: see
  [What it is allowed to do](#what-it-is-allowed-to-do).
- **Agents given the same template share one tool, and its
  accounts.** A template that differs in anything, its `authorizer`
  included, keeps accounts of its own.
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
  whomever the agent names, or to everyone where it names nobody, with
  the page to open and the code to enter. You see it in the Diverge
  viewer, among the requests made of you. The code is good for about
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

What its template's `authorizer` allows. It makes three requests, and
gives a justification with each:

| request | what for |
|---|---|
| `requests/create` | to ask a person to sign an account in, for `add_account` |
| `identities/login` | to sign an identity in on the civilization's host, for `add_identity` |
| `identities/list` | to say which identities are on the civilization's host, for `list_identities` |

`"admin"` allows all three, and everything else on your civilization.
To allow it only these, name an authorizer tool of yours that does.
With `"none"` those three tools fail, and the others work.

**A token is the account.** The tool has an API that answers an
account's token to another tool, such as Registry-Diverge-Network.
There is nothing in it for you to call. Whoever is allowed `tools/api`
on this tool can act as every account it keeps, at
`identity.diverge.network` and at the registry. That includes every
account, agent and tool with full access, such as one whose authorizer
is `"admin"`. A request through a public URL is always refused.

## What it keeps

Each account, with its sign-in, until the tool's template is deleted.

Another template starts with no accounts, one of a new release of this
image included: they are signed in again.

## If it does not work

| what the agent is told | why | what to do |
|---|---|---|
| The tool is not authorized | Its `authorizer` refused what it asked for, and what it said follows | Have the authorizer allow it, if you mean to |
| The request would go to nobody | Nobody the agent named exists | Name an account that exists, or leave `recipients` out |
| Nobody signed in in time | The request was not seen, or the code ran out | Watch for the request, and have the agent add the account again |
| The account is signed out at its issuer | GitHub or Google no longer accepts its sign-in | Add the account again |
| The username is refused | The account has one already, or another account has that one | An account keeps the one it has; otherwise choose another |
| The account owns no identity | It has no username yet | Set one first |

Source: [github.com/divergenetwork/Diverge-Network-Tools](https://github.com/divergenetwork/Diverge-Network-Tools), in the folder [`Identity-Diverge-Network`](https://github.com/divergenetwork/Diverge-Network-Tools/tree/main/Identity-Diverge-Network).
