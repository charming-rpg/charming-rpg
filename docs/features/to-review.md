# To Review Later

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Multi-player and session management, after the MVP. FEATURES.md currently covers Users, Roles, Visibility and Concurrency, but not how people actually get into and out of a game, e.g.
  - Accounts and authentication: built, through OpenID Connect (see Signing in in docs/server/signing-in.md)
  - Creating game worlds, inviting players, and joining and leaving a game: creating and joining are built; leaving is not
  - Sessions: starting and ending a play session, attendance, and what happens to absent players' characters (see Sessions in docs/engine/seats.md). Scheduling sessions is a calendar's, integrated and never built (see Scheduling sessions: integrated, never built, in BACKLOG.md)
  - Presence (who is online), disconnection and reconnection part way through a tick or Prompt
  - Hosting: a central server, a GM-hosted server, or both
