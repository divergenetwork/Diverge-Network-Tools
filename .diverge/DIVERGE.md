---
{
  "type": "tool",
  "name": "diverge-network-tool",
  "description": "Identity credentials, and the Diverge registry and identity APIs, for agents.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments a tool of this image is made with.",
    "type": "object",
    "properties": {
      "greeting": {
        "description": "What a greeting begins with. Absent, `Hello`.",
        "type": "string",
        "default": "Hello"
      }
    },
    "additionalProperties": false
  },
  "memory": 268435456,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "instance",
  "frontend": true,
  "api": true
}
---
# Diverge-Network-Tool

A tool that manages identity credentials, and lets agents use the
Diverge registry and identity APIs.

It is hello world for now. It greets, and keeps its greetings, and has
none of what it is for yet.

## Arguments

```json
{ "greeting": "Hello" }
```

- **`greeting`:** what a greeting begins with. Absent, `Hello`.

It takes no credential.

## Tools

| tool | what it does |
|---|---|
| `hello` | greets `name`, or the world, and keeps the greeting |
| `greetings` | the latest greetings kept, the newest first |
| `daemon_version` | the version of the Diverge daemon it runs under |

## Frontend

A page that lists the greetings and adds one.

## API

- `GET /api/greetings`: the latest greetings, the newest first.
- `POST /api/greetings`, with `{"name":…}` or `{}`: greets, keeps the
  greeting and answers it, `201`.

## What it needs

256 MiB of memory and 256 MiB of disk. It asks the daemon for no
permission.
