# Diverge-Network-Tool

A tool for [Diverge](https://github.com/divergenetwork/Diverge) that
manages identity credentials, and lets agents use the Diverge registry
and identity APIs.

| | |
|---|---|
| **Image** | [`registry.diverge.network/diverge/diverge-network-tool`](https://diverge.network/registry/diverge/diverge-network-tool) |
| **How to use it** | [`.diverge/DIVERGE.md`](.diverge/DIVERGE.md) |
| **Built for** | Diverge 1.0.3 |

It keeps accounts. A GitHub or a Google account is signed in by a
person: the tool puts a request, which gives the page to open and the
code to enter, to whoever its caller names, waits for the sign-in, and
withdraws the request. The accounts are kept in the image's database.

With an account, it adds identities to the daemon: a subject of
`identity.diverge.network`, signed in on the daemon's host, with the
tool approving the login as the account.

| tool | what it does |
|---|---|
| `list_accounts` | the accounts the tool keeps |
| `add_account` | has a person sign a GitHub or a Google account in, and keeps it |
| `remove_account` | forgets an account |
| `set_account_username` | sets an account's username, once and for good |
| `add_identity` | signs an identity of an account's in on the daemon's host |

The rest of what an agent does with an account, at
`identity.diverge.network` and at the registry, is to come.

## Releasing

The image is released by hand, from Actions: **release**. Its version
is the `version` in `Cargo.toml`, and it is published as
`registry.diverge.network/diverge/diverge-network-tool`, tagged with
that version and `latest`.

The registry repository `diverge/diverge-network-tool` is not made yet,
and neither is its trusted publisher. A release fails in its first job,
saying so, until both are there.

## License

[MIT](LICENSE), © Objective Artificial Intelligence, Inc.
