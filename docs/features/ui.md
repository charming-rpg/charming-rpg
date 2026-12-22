# UI

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* UI is an abstract View model in the game server
* Various concrete views, e.g. web browser, phone app, plain TTY, MCP server may use the abstract view API
* Concrete UIs should allow players to inspect the views, use dialogs and editors, and submit events via trigger widgets like buttons or dialogs
* AI GM assistant via the MCP server, e.g. to summarise sessions, suggest rulings for conflicts, or run NPCs, limited to what the GM's Role may see and do
