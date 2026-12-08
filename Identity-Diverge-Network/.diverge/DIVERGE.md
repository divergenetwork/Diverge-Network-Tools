---
{
  "type": "tool",
  "name": "identity-diverge-network",
  "description": "Accounts at identity.diverge.network, and the identities they own, for agents.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments a tool of this image is made with.\n\nOne: the `namespace` whose accounts the tool keeps. The accounts\nthemselves are signed in through the tool, and are no argument.",
    "type": "object",
    "properties": {
      "namespace": {
        "description": "The namespace whose accounts this tool keeps: 1 to 64 letters,\ndigits, `-`, `_` and `.`. A template's id is made from its\narguments, so a tool made with one namespace is another tool\nthan one made with another, and the two share no account: each\nlists, signs in, and answers the tokens of its own. Another\ntool that uses this one's accounts is made with the same\nnamespace, and so reaches this one and no other.",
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

A tool that manages identity credentials, and lets agents use
`identity.diverge.network`.

It keeps **accounts**: GitHub and Google accounts, each signed in by a
person the tool asks. An account is what proves its owner to
`identity.diverge.network` and to the registry. With one, it adds
**identities** to the daemon: subjects of `identity.diverge.network`,
signed in on the daemon's host.

## Arguments

```json
{ "namespace": "my-team" }
```

- **`namespace`:** whose accounts this tool keeps. Required: 1 to 64
  letters, digits, `-`, `_` and `.`.

**A namespace's accounts are its own.** A template's id is made from
its arguments, so a tool made with one namespace is another tool than
one made with another, and each keeps its accounts in its own
template's database. A tool lists, signs in, removes and answers the
tokens of its own namespace's accounts, and has no way to another's.

A tool that uses this one's accounts, as
[Registry-Diverge-Network](https://diverge.network/registry/diverge/registry-diverge-network)
does, is made with the same namespace, and so reaches this tool and no
other.

It takes no credential. The accounts it keeps are signed in through
it.

## Tools

| tool | what it does |
|---|---|
| `list_accounts` | the accounts the tool keeps |
| `add_account` | has a person sign a GitHub or a Google account in, and keeps it |
| `remove_account` | forgets an account |
| `set_account_username` | sets an account's username, once and for good |
| `list_identities` | the identities an account owns, and whether each is on the daemon |
| `add_identity` | signs an identity of an account's in on the daemon's host |
| `list_refresh_tokens` | where one identity is signed in |
| `delete_refresh_token` | ends one sign-in of an identity |

### A list is a page

Every lister here answers a sorted list, a page at a time, and takes
the same three members, each optional:

- **`count`:** how many to answer at most. Absent, 50.
- **`after`:** only what is after this item. The last item of one
  answer, to have the next page.
- **`before`:** only what is before this item. Alone, it asks for the
  page that ends just before it.

Each answers, beside its items, `more_before` and `more_after`:
whether there is more before the page and after it. What names an item
for `after` and `before` is said with each lister.

### `list_accounts`

It answers `accounts`, sorted by `account`, which is also what `after`
and `before` name:

```json
{ "accounts": [
  { "account": "github.12345", "issuer": "github", "id": "12345", "username": "ronald", "added": 1796240000 }
], "more_before": false, "more_after": false }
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

### `list_identities`

The identities an account owns at `identity.diverge.network`.

```json
{ "account": "github.12345" }
```

It answers `identities`, sorted by `name`, which is also what `after`
and `before` name:

```json
{ "identities": [
  { "subject": "ronald.daemon", "name": "daemon", "refresh_tokens": 2, "on_daemon": true },
  { "subject": "ronald.laptop", "name": "laptop", "refresh_tokens": 1, "on_daemon": false }
], "more_before": false, "more_after": false }
```

- **`subject`** is the whole identity, `<username>.<name>`, and
  **`name`** its second part.
- **`refresh_tokens`** is in how many places it is signed in.
- **`on_daemon`** is whether the daemon's host is one of them, as the
  daemon itself says.
- **Only an identity signed in somewhere is listed.** One with no
  sign-in left is gone, until it is signed in again.
- An account with no username owns none.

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

### `list_refresh_tokens`

Where one identity is signed in. Each sign-in is one refresh token.

```json
{ "account": "github.12345", "name": "daemon" }
```

It answers `refresh_tokens`, sorted by `id`, which is also what
`after` and `before` name. An id never changes, so the order holds
from one page to the next:

```json
{ "refresh_tokens": [
  { "id": "5f0c…", "created": 1796240000, "ip": "203.0.113.7", "user_agent": "diverge-daemon/1.0.3",
    "last_used": 1796243600, "last_ip": "203.0.113.7" }
], "more_before": false, "more_after": false }
```

- **`id`** is what `delete_refresh_token` takes.
- **`ip`** and **`user_agent`** are from where, and by what, the
  sign-in was begun; **`last_used`** and **`last_ip`** where it was
  last spent. Times are seconds since 1970.
- The token itself is never answered.

### `delete_refresh_token`

Ends one sign-in of an identity.

```json
{ "account": "github.12345", "name": "daemon", "id": "5f0c…" }
```

It answers `deleted`, false where the identity has no such refresh
token.

- **Whatever holds that sign-in gets no new token**, and stops working
  as the identity within minutes: tokens already issued last until
  they expire.
- **On the daemon's host, that is the daemon's own use of the
  identity.** Look at `ip` and `user_agent` before deleting one.
- **It cannot be undone.** The identity is signed in again: with
  `add_identity`, for the daemon's host.
- An identity whose last refresh token is deleted is gone until it is
  signed in again.

## API

For another tool that works for an account at
`identity.diverge.network` or at the registry, over the tool's own
connection to the daemon: the accounts there are, and an account's
token.

```text
GET /api/accounts
```

```json
{ "accounts": [
  { "account": "github.12345", "issuer": "github", "id": "12345", "username": "ronald", "added": 1796240000 }
] }
```

Every account the tool keeps, sorted by `account`, each as
`list_accounts` states it, and with no token: for a tool that lets its
own caller choose an account to work as.

| request | whose token |
|---|---|
| `GET /api/accounts/{account}/token` | the account written `<issuer>.<id>`, as `list_accounts` names it |
| `GET /api/usernames/{username}/token` | the account whose username that is: the namespace it owns at the registry |

Both answer the same:

```json
{ "account": "github.12345", "issuer": "github", "username": "ronald", "token": "…", "expires": null }
```

- **`token`** is the one of the account's that
  `identity.diverge.network` and the registry take: GitHub's access
  token, Google's ID token. It is good now, renewed first where it had
  expired.
- **`expires`** is when it stops being good, in seconds since 1970, or
  `null` for one that does not expire, as GitHub's does not. Keep the
  token until then, and ask again for the next. A token answered has
  at least a minute left.
- **`issuer`** is what the token is presented with: at the registry,
  `Authorization: Bearer <issuer>:<token>`.
- **`username`** is `null` where the account has set none.

| status | meaning |
|---|---|
| `403` | the request carries no caller the daemon named, or is the public's |
| `404` | no such account is kept |
| `409` | the account is signed out at its issuer: `add_account` signs it in again |
| `502` | the database, or the issuer, could not be asked |

Each failure is `{"error":…}`.

**A token is the account.** Whoever the daemon lets use this tool's
API can act as every account it keeps, at `identity.diverge.network`
and at the registry. Give that grant narrowly. A request through a
public URL is always refused.

## What it keeps

It is `lazy`, and its scope is `template`: declared as a dependency,
there is one of it for every agent that declares it, from any agent
template.

The accounts, in its **template's** database, and nowhere else: every
tool made from this tool's template keeps, and reaches, the same
accounts, and a tool of another template none of them. The namespace
is the template's one argument, so the accounts are the namespace's.
Each is kept with the tokens its issuer answered, which are the
account. Whoever may call this tool may use every account of its
namespace.

A template's id is made from its image too. **A new release of this
image is a new template, with no account**: the accounts are signed in
again after one.

**Tokens are kept good.** One that has expired is renewed at its
issuer before it is used, and the renewed one kept. Google's expire in
an hour; GitHub's do not. An account its issuer no longer answers for
is signed out, and is signed in again with `add_account`.

**Many callers at once are safe.** Any number of calls, in any number
of containers of the image, read a good token at once, with no lock
and no waiting. An expired one is renewed by exactly one of them, and
the rest use what it wrote.

## What it needs

128 MiB of memory and 256 MiB of disk, and the network: it reaches
GitHub, Google and `identity.diverge.network`.

Of the daemon, two things:

- **To put a request to anyone:** the `request` action over accounts,
  over agents, over standalone tools and over dependency tools.
- **To sign an identity in on its host:** `login` over identities,
  both the one that makes an identity and the one that replaces one.
- **To list the identities on its host:** `list` over identities, for
  `on_daemon`.
