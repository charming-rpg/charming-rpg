# Activation States and Text

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Activation States (see Activation States in docs/features/inventory.md) are not built. These rules are reserved so that text written now stays valid when they are added. The full specification of Activation States is in STATES.md.

## Reading states

* Each state an entity's type declares is readable as a boolean: `self.state.<name>`, e.g. `self.state.worn`, `self.state.lit`
* State names are lower case, as they are structure: they change only through transitions, never through `set` or `change`
* Each state declaration has a `label` for display (e.g. "Attuned"), so views can show an item's states as "Worn, Attuned"
* Templates can use states, e.g. `name = "Torch${self.state.lit ? " (lit)" : ""}"`
* A `name`, `description` or Derived Attribute which reads a state is recalculated when the state changes, like any other dependency

## Modified names and descriptions

`name` and `description` have a base value and an effective value, like other attributes (see Modified values in docs/dsl/language-rules.md)
* The base value is the result of the entity's own template
* Text modifiers can add a prefix or suffix, or replace the text, while they are active, e.g. a Condition giving "Uugh (asleep)", or a curse giving "Sword (cursed)" once identified
* `self.name` gives the effective name, and `base(self.name)` gives the base name. A `name` template which reads `self.name` depends on itself, and is reported as a circular dependency
* Disguises, illusions and unidentified items replace the name or description only for some viewers. A log message keeps a name as it was written (see Log messages in docs/dsl/text-templates.md), so for these, the message must also keep the name each viewer was allowed to see

## Transitions and their text

* State transitions are an effect (e.g. `effect "transition" { enter = input.target.state.attuned }`), used by actions and rules, rather than a separate kind of block which players use directly. Actions such as "Attune Ring" or "Light Torch" give the transition its `label` and `message`
* A transition's own `require` blocks, with templated `reason`s, say why it cannot happen (e.g. "Cursed! Cannot take off."). An action using a transition which cannot happen is shown as unavailable with that reason, exactly like an action's own requirements
