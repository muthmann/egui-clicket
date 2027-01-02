---
title: The inbox
description: Collect tickets from testers who don't have your code, for free.
order: 6
---

Tickets are files on the computer your app runs on. That is no help when somebody else tests it. For
them there is the inbox: they send a ticket from your app, and your team reads it in the browser. It is
free, [within limits](/#inbox).

## Connect your app

Sign in with GitHub. Create a team and a project. The setup page of the project shows the lines to add to your app, with its address and key.

The key ends up in the app you ship, so everybody can find it. All it can do is add tickets, never read
them. If somebody misuses it, replace it on the setup page.

Testers need no account.

Your coding agent can do all of this except the signing in, see [Set up by an agent](/docs/agents/).

## What your team sees

A ticket holds the comment, the element, texts next to it, its source line and a picture of the part of
the window around it. Tell your testers that such a picture is sent, because it can show their data.

To add somebody to your team, enter an e-mail address they have confirmed on GitHub, and tell them to sign
in. Everybody in the team reads, answers, releases and deletes tickets. Only owners manage projects and
people. Whoever creates the team is its owner and can make others owners too.

## Move a ticket to GitHub or GitLab

Enter the address of your project there on the setup page, also on your own GitLab. Every ticket then has a
button that opens a filled-in issue in your browser. You check it and create it there, so Clicket needs no
access to your project. The picture stays in the inbox and the issue links to it. Only your team can open
that link.

## Coding agents

An agent sees a ticket only after somebody in your team has released it. Read it first: a stranger wrote
its text, and it could try to mislead your agent.

The agent gets the released tickets with a token of your team, fixes them in your code, and answers your
testers:

1. On the page of your team, under **Access for coding agents**, create a token. It is shown once.
2. Set it where your agent runs, then start the agent in the same terminal:

   ```sh
   export CLICKET_TOKEN=ct_…
   ```

   In PowerShell that is `$env:CLICKET_TOKEN = "ct_…"`. Do not paste the token into the chat, and keep it out of
   your code. Whoever has it can read and answer all released tickets of your team.

3. Open a ticket, read it, and choose **Release to agents**.
4. Choose **Copy for agent** next to the token and give your agent this text. It says where the tickets are, how
   to find the code, and how to answer.

Your testers see the status and the answer in the app. The page of your team says when a token was last used,
and you can revoke it there.

## When your team has no room left

Tickets and storage count for all projects of your team together, and closed tickets count until they are
deleted. Without room there are no new tickets until you delete some, in any project. A ticket the inbox
refuses stays on the tester's computer.

## Take your tickets with you, or delete them

The setup page has a download with all tickets of the project: a ZIP file with the texts as JSON and the
pictures.

You can delete a ticket, a project, the team or your account at any time. Closed tickets are deleted 90
days after their last change. You can set between 1 and 3,650 days for each project. Encrypted backups keep
what was deleted for up to 30 days more.
