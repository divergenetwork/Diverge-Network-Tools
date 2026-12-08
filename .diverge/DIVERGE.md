---
{
  "type": "tool",
  "name": "diverge-network-tool",
  "description": "Identity credentials, and the Diverge registry and identity APIs, for agents.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments a tool of this image is made with.\n\nNone. `{}` is the one value. The accounts the tool keeps are signed\nin through it, and are no argument.",
    "type": "object",
    "additionalProperties": false
  },
  "memory": 268435456,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "instance"
}
---
# Diverge-Network-Tool

A tool that manages identity credentials, and lets agents use the
Diverge registry and identity APIs.

It keeps **accounts**: GitHub and Google accounts, each signed in by a
person the tool asks. An account is what proves its owner to
`identity.diverge.network` and to the registry. With one, it adds
**identities** to the daemon: subjects of `identity.diverge.network`,
signed in on the daemon's host.

## Arguments

None: `{}`. It takes no credential. The accounts it keeps are signed
in through it.

## Tools

| tool | what it does |
|---|---|
| `list_accounts` | the accounts the tool keeps |
| `add_account` | has a person sign a GitHub or a Google account in, and keeps it |
| `remove_account` | forgets an account |
| `set_account_username` | sets an account's username, once and for good |
| `add_identity` | signs an identity of an account's in on the daemon's host |

### `list_accounts`

It takes nothing, and answers `accounts`:

```json
{ "accounts": [
  { "account": "github.12345", "issuer": "github", "id": "12345", "username": "ronald", "added": 1796240000 }
] }
```

- **`account`** names the account, written `<issuer>.<id>`.
- **`username`** is the account's username at
  `identity.diverge.network`: the first part of every subject of its,
  and its namespace at the registry. It is always there, and is
  `null` where the account has set none.
- **`added`** is when it was signed in here, in seconds since 1970.
- No token is ever answered.

### `add_account`

An account is signed in by a person, at its issuer's own page, with a
code. The tool has no page to show the code on, so it asks: it puts a
**request** to whoever is named, which says the page to open and the
code to enter.

```json
{
  "issuer": "github",
  "recipients": { "accounts": [{ "issuer": "https://identity.diverge.network", "subject": "ronald.admin" }] },
  "timeout_seconds": 300
}
```

- **`issuer`:** `github` or `google`. Required.
- **`recipients`:** who is asked. Any of `accounts`, `account_tags`,
  `agents`, `agent_tags`, `standalone_tools`, `standalone_tool_tags`,
  `dependency_tools` and `dependency_tool_tags`, each a list, so more
  than one of each. The request goes to every one named. Absent, it
  goes to everyone the tool may ask.
- **`timeout_seconds`:** how long to wait for the sign-in. Absent, and
  at most, for as long as the issuer's code is good: about fifteen
  minutes at GitHub, thirty at Google.

What happens, in order:

1. The tool asks the issuer for a code.
2. It puts the request. One that would go to nobody ends the call
   there.
3. It waits for the sign-in itself, not for an answer to the request:
   nobody has to answer.
4. When the wait ends, however it ends, the request is withdrawn.
5. An account signed in is kept, in place of what was kept of it
   before, and answered: `account`, `issuer`, `id`, `username`.

A sign-in that is denied, or that nobody makes in time, is the tool's
error, and nothing is kept.

Whoever enters the code signs in **their own** account: the request
names no account, and the account added is the one of the person who
signed in.

### `remove_account`

```json
{ "account": "github.12345" }
```

It answers `removed`, false where no such account was kept. The
account's sign-in is deleted here and ended nowhere else. It cannot be
undone: the account is signed in again to have it back.

### `set_account_username`

An account's username is the first part of every identity of its, and
its namespace at the registry. An account with none owns no identity.

```json
{ "account": "github.12345", "username": "ronald" }
```

- **`account`:** the account, as `list_accounts` names it. Required.
- **`username`:** 1 to 39 of `a-z`, `0-9`, `-` and `_`, beginning and
  ending with a letter or a digit, with no two of `-` and `_` next to
  each other. Required.

It answers `account` and `username`, as it was set.

- **Once, and for good.** A username is never changed and never given
  up. An account that has one already is refused, with the one it has.
- A username that another account has, or that nobody may have, is
  refused: choose another.

### `add_identity`

An identity at `identity.diverge.network` is `<username>.<name>`: the
username of the account that owns it, and a name the owner chooses.
This signs one in on the daemon's host, where the daemon and what it
runs can then be that identity.

```json
{ "account": "github.12345", "name": "daemon-b" }
```

- **`account`:** the account, as `list_accounts` names it. Required.
- **`name`:** the identity's name, 1 to 64 of `a-z`, `0-9`, `-` and
  `_`. Required. The identity is `<username>.<name>`, the username the
  account's.

It answers the identity: `issuer`, which is
`https://identity.diverge.network`, and `subject`.

- **Nobody enters a code.** The daemon begins the login on its host,
  and the tool approves it, as the account.
- **New or not, the same.** A name never used before begins a new
  identity. One used before signs the same identity in again.
- **The account has a username**, or it owns no identity and the call
  is refused. `set_account_username` sets one.

## What it keeps

The accounts, in the **image's** database: every tool of this image on
the daemon keeps, and reaches, the same accounts. Each is kept with
the tokens its issuer answered, which are the account. Whoever may
call this tool may use every account it keeps.

## What it needs

256 MiB of memory and 256 MiB of disk, and the network: it reaches
GitHub, Google and `identity.diverge.network`.

Of the daemon, two things:

- **To put a request to anyone:** the `request` action over accounts,
  over agents, over standalone tools and over dependency tools.
- **To sign an identity in on its host:** `login` over identities,
  both the one that makes an identity and the one that replaces one.
