// A seated character who went to another map: the GM is told where, in the
// reminders at the foot of the screen (see To hand in PAGE.md).
import { refresh } from "./actions.js";
import { button, dialog, el, session } from "./app.js";
import { show } from "./dialogs.js";
import { edit } from "./mapmoving.js";
import { mapHolding, shownName } from "./table.js";
import { render } from "./play.js";
import { h, hbutton } from "./vdom.js";

const mapName = (id) => (session.allMaps ?? session.maps ?? []).find((m) => m.id === id)?.name ?? "another map";

/** The seated characters, but `except`, still on the map `from`. */
function othersOn(from, except) {
  const table = session.table;
  return (table?.entities ?? []).filter((r) => r.seat && r.id !== except && mapHolding(table, r.id) === from);
}

/** The cards of those who went, for the reminders' panel. */
export function leaverCards() {
  return (session.leavers ?? []).map((note) =>
    h(
      "div",
      { className: "map-reminder map-leaver", key: `went-${note.id}` },
      h("p", { className: "map-reminder-title" }, `${note.name} went to ${mapName(note.to)}.`),
      h(
        "div",
        { className: "buttons" },
        hbutton("Show", () => {
          session.mapId = note.to;
          session.tab = "map";
          refresh();
        }),
        othersOn(note.from, note.id).length > 0
          ? hbutton("Bring the others", () => bringOthers(note))
          : null,
        hbutton("Done", () => {
          session.leavers = session.leavers.filter((n) => n !== note);
          render();
        }),
      ),
    ));
}

/** Asks which of the others to bring to the map `note.name` went to, all
 * ticked, and brings them as the Maps dialog's Bring everyone here does:
 * to the map's entry for the map they leave, setting nothing off. */
function bringOthers(note) {
  const others = othersOn(note.from, note.id);
  const boxes = others.map((row) => {
    const box = el("input", { type: "checkbox", checked: true });
    box.ariaLabel = shownName(session.table, row);
    return { row, box };
  });
  show(
    `Bring the others to ${mapName(note.to)}`,
    el("p", { className: "hint" }, `Brings them from ${mapName(note.from)}, to beside ${note.name}, with their hirelings. Nothing is set off. Untick whoever stays.`),
    ...boxes.map(({ row, box }) => el("label", { className: "map-option" }, box, ` ${shownName(session.table, row)}`)),
    el(
      "div",
      { className: "buttons" },
      button("Bring them", async () => {
        const stay = (session.table?.entities ?? [])
          .filter((r) => r.seat && !boxes.some((b) => b.row.id === r.id && b.box.checked))
          .map((r) => r.id);
        const brought = boxes.filter((b) => b.box.checked).map((b) => b.row.id);
        dialog.close();
        // The GM did that: those brought need no note of their own
        session.bringing = new Map(brought.map((id) => [id, note.to]));
        await edit({ kind: "bring", map: note.to, leave_out: stay });
      }),
    ),
  );
}
