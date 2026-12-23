# Diverge-Network-Tools

Tools for [Diverge](https://github.com/divergenetwork/Diverge) that
let agents use the Diverge network's own services.

| image | folder | what it is |
|---|---|---|
| [`registry.diverge.network/diverge/identity-diverge-network`](https://diverge.network/registry/diverge/identity-diverge-network) | [`Identity-Diverge-Network`](Identity-Diverge-Network) | accounts at `identity.diverge.network`, and the identities they own |
| [`registry.diverge.network/diverge/registry-diverge-network`](https://diverge.network/registry/diverge/registry-diverge-network) | [`Registry-Diverge-Network`](Registry-Diverge-Network) | `registry.diverge.network`: what it holds read, repositories managed, images published |

Each has a page of its own that says how to give it to an agent, and
what the agent can then do:

- [Identity-Diverge-Network](Identity-Diverge-Network/.diverge/DIVERGE.md)
  keeps GitHub and Google accounts, each signed in by a person it
  asks, and with one signs identities in on the civilization's host.
- [Registry-Diverge-Network](Registry-Diverge-Network/.diverge/DIVERGE.md)
  reads what the registry holds, manages what an account owns there,
  and publishes images. It keeps no account: it acts as the accounts
  of an identity tool made with the same namespace.

Both are built for Diverge 1.0.6.

What follows is for building tools that use these, and for releasing
them.

## The identity tool's API

For another tool that works for an account at
`identity.diverge.network` or at the registry, as the registry tool
does: the accounts there are, and an account's token. It is reached
over the calling tool's own connection to the civilization, which must let
it use `api` over the identity tool.

```text
GET /api/accounts
```

```json
{ "accounts": [
  { "account": "github.12345", "issuer": "github", "id": "12345", "username": "ronald", "added": 1796240000 }
] }
```

Every account the tool keeps, sorted by `account`, with no token.

| request | whose token |
|---|---|
| `GET /api/accounts/{account}/token` | the account written `<issuer>.<id>` |
| `GET /api/usernames/{username}/token` | the account whose username that is |

Both answer the same:

```json
{ "account": "github.12345", "issuer": "github", "username": "ronald", "token": "…", "expires": null }
```

- **`token`** is the one of the account's that
  `identity.diverge.network` and the registry take: GitHub's access
  token, Google's ID token. It is good now, renewed first where it had
  expired.
- **`expires`** is when it stops being good, in seconds since 1970, or
  `null` for one that does not expire. A token answered has at least a
  minute left.
- **`issuer`** is what the token is presented with: at the registry,
  `Authorization: Bearer <issuer>:<token>`.

| status | meaning |
|---|---|
| `403` | the request carries no caller the civilization named, or is the public's |
| `404` | no such account is kept |
| `409` | the account is signed out at its issuer |
| `502` | the database, or the issuer, could not be asked |

Each failure is `{"error":…}`.

The identity tool is named by its tool template's id: the hash of its
image's digest, no extras, and `{"namespace": …}`. The registry tool
computes it in `Registry-Diverge-Network/src/auth.rs`.

## Releasing

Each image is released by hand, from Actions: **release
identity-diverge-network** or **release registry-diverge-network**.
Its version is the `version` in the image's own `Cargo.toml`, and it
is published under `registry.diverge.network/diverge/`, tagged with
that version and `latest`.

A release of the identity tool is a new digest, which the registry
tool names in `Registry-Diverge-Network/src/auth.rs` and shows in its
own `DIVERGE.md`: put it in both, and release the registry tool after
it.

## License

[MIT](LICENSE), © Objective Artificial Intelligence, Inc.
