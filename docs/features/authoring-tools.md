# Authoring Tools

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Explain: for any Derived Attribute, show how its value was calculated, listing each attribute, modifier and rule which contributed (e.g. "Why is my AC 17?"). Built in MVP 17 as attribute provenance: a value's explanation, with each read and each status's part, and for a stored value its history of changes, on the sheet, the GM's screen, character creation and the TTY (see Explain in docs/engine/explain.md)
* Explain for events: show which rules an event triggered, and why other rules did not trigger
* Explain for inactive rules: show rules which would apply but are not active, and which Activation State is missing (e.g. "Ring of Protection +1 AC: inactive, ring is worn but not attuned")
* Game definition language editor with syntax highlighting, completion and validation
* Rule debugger, which can step through a tick Pass by Pass and rule by rule, and inspect the world rule queue and Watcher states
* Unit tests for game systems and scenarios: set up a world state, submit events, and check the resulting state
* A sandbox game world for trying out rules without affecting a real game
