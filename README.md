# Diverge-Network-Tools

Tools for [Diverge](https://github.com/divergenetwork/Diverge) that
let agents use the Diverge network's own services.

| image | folder | what it is |
|---|---|---|
| [`registry.diverge.network/diverge/identity-diverge-network`](https://diverge.network/registry/diverge/identity-diverge-network) | [`Identity-Diverge-Network`](Identity-Diverge-Network) | accounts at `identity.diverge.network`, and the identities they own |
| [`registry.diverge.network/diverge/registry-diverge-network`](https://diverge.network/registry/diverge/registry-diverge-network) | [`Registry-Diverge-Network`](Registry-Diverge-Network) | `registry.diverge.network`: what it holds read, repositories managed, images published |

## Identity-Diverge-Network

It keeps accounts. A GitHub or a Google account is signed in by a
person: the tool puts a request, which gives the page to open and the
code to enter, to whoever its caller names, waits for the sign-in, and
withdraws the request. The accounts are kept in the image's database.

With an account, it sets the account's username, and adds identities
to the daemon: a subject of `identity.diverge.network`, signed in on
the daemon's host, with the tool approving the login as the account.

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

It also has an API, for another tool that works for an account: the
account's token, good now, and when it expires. The registry tool is
to have its credentials from there.

It is lazy, and its scope is `template`. How to use it is
[`Identity-Diverge-Network/.diverge/DIVERGE.md`](Identity-Diverge-Network/.diverge/DIVERGE.md).
It is built for Diverge 1.0.3.

## Registry-Diverge-Network

It reads what the registry holds: repositories, their tags and
images, and what each image says of itself. That needs no account, and
works.

It also manages what an account owns there, and publishes images
from the daemon's Stores: repositories made and deleted, tags and
images removed, publishers named, the version of Diverge an image is
built for stated, and stars. Every tool takes an `account` to act as.

It keeps no account itself: it asks the identity tool for an
account's token, through the daemon. That is written, and does not
work yet: the identity tool it asks is a placeholder in this build. So
a read as nobody works, and whatever needs a credential is refused,
saying so.

How to use it is
[`Registry-Diverge-Network/.diverge/DIVERGE.md`](Registry-Diverge-Network/.diverge/DIVERGE.md).

## Releasing

Each image is released by hand, from Actions: **release
identity-diverge-network** or **release registry-diverge-network**.
Its version is the `version` in the image's own `Cargo.toml`, and it
is published under `registry.diverge.network/diverge/`, tagged with
that version and `latest`.

Neither image's registry repository is made yet, and neither is its
trusted publisher. A release fails in its first job, saying so, until
both are there.

## License

[MIT](LICENSE), © Objective Artificial Intelligence, Inc.
