---
title: Sending tickets
description: Turn tickets into GitHub or GitLab issues, or send them to your own server.
order: 5
---

Tickets stay on your computer until you send them. Each target you configure adds a button to every
ticket. The button sends that one ticket.

## GitHub

```toml
[github]
repo = "owner/name"
labels = ["ui-feedback"]
method = "browser"
```

With `"browser"`, the default, a filled-in issue page opens. It needs no token, and you read the text
before anyone else does. With `"gh"`, the issue is created directly by the
[GitHub command line tool](https://cli.github.com), which must be installed and signed in.

Screenshots are not included, because GitHub has no public way to upload them.

## GitLab

```toml
[gitlab]
project = "group/subgroup/name"
url = "https://gitlab.example.com"
labels = ["ui-feedback"]
method = "glab"
include_screenshot = true
```

Leave out `url` for gitlab.com. `method` is `"browser"` by default, as for GitHub. With `"glab"`, the
[GitLab command line tool](https://docs.gitlab.com/cli/) creates the issue. Only then can the picture of
the element be uploaded too.

Sign in to your own server once:

```sh
glab auth login --hostname gitlab.example.com
```

The tool keeps the token and knows the certificates of your server. Clicket sees neither.

## Your own server

Turn on the `webhook` feature:

```sh
cargo add egui-clicket --features webhook
```

```toml
[webhook]
url = "https://example.org/tickets"
token_env = "FEEDBACK_TOKEN"
include_screenshot = false
```

`token_env` is the name of the environment variable that holds a bearer token, not the token itself.
The address must start with `https://`, except on localhost.

Your server receives a `POST` with this JSON:

```json
{
  "ticket": { "id": 1, "kind": "Wording", "comment": "…", "elements": [] },
  "markdown": "…",
  "element_png_base64": "…"
}
```

It may answer with `{"url": "…"}`. Clicket saves that address in the ticket.
