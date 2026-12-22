# Time and Turns

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* The game world switches between Time Modes, e.g. entering combat switches to structured time, ending combat switches back to free time
* In structured time, the engine tracks the current Round, Turn and Phase, and generates events at each boundary (e.g. "start of turn", "end of round") which rules can trigger on
* Initiative is calculated by game system rules, can be re-rolled or manually reordered by the GM, and supports ties, delays and readied actions. Reordering, delaying and rolling each round are built (see The GM in docs/engine/gm.md), and readied actions (see Turns and Encounters in docs/engine/turns.md)
* Game Time is advanced by Rounds in structured time, and by GM or rule controlled jumps in free time (e.g. "8 hours pass")
* **The GM controls when time advances.** The engine never advances Game Time by itself, and real time never advances it. Rules may say when time would advance (e.g. a round ends once everyone has acted, or a rest takes 8 hours), but the GM can always hold time, advance it, or skip ahead. A player asking to wait is a request to the GM
* Game Effects with a Duration expire automatically when Game Time reaches their end, and show their remaining duration in views
