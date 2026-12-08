# Diverge-Network-Tool

A tool for [Diverge](https://github.com/divergenetwork/Diverge) that
manages identity credentials, and lets agents use the Diverge registry
and identity APIs.

| | |
|---|---|
| **Image** | [`registry.diverge.network/diverge/diverge-network-tool`](https://diverge.network/registry/diverge/diverge-network-tool) |
| **How to use it** | [`.diverge/DIVERGE.md`](.diverge/DIVERGE.md) |
| **Built for** | Diverge 1.0.3 |

It is hello world for now: the tool scaffold of
[Developer](https://github.com/divergenetwork/Developer), under its own
name. It greets and keeps its greetings, with MCP tools, a frontend, an
API and a database, and none of what it is for yet.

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
