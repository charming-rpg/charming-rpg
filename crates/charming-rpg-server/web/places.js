// A place and its map, asked for in one form (see Adding a place in
// docs/page/gm-screen.md): its name, what is seen there, its kind where the game has more
// than one place with a map, its grid, a hex grid's orientation, its size
// and scale, and whether the party sees only what it sees. The guide's
// Add a place writes it into a design; The world's Add a map... makes it
// in a world. Each says what to do with what is given.
import { el } from "./app.js";

export const Places = (() => {
  /**
   * The form. `types` are the kinds of place with a map, `words` what each
   * says of itself, `{type: {label, short, help}}` (see `type_words` in
   * the guide), `sees` whether
   * the game's creatures see, `scale` the scale to start with, `units` what
   * the game measures it in, `submit`
   * the button's words, `main` whether it is the main one, `describe`
   * whether it asks what is seen there, `more` a part of the caller's put
   * before its button, and
   * `onSubmit(values)` what is done with them:
   * `{name, description, type, grid, orientation, columns, rows, scale,
   * fog}`, `grid` one of "square", "hex" and "none", and with "none" no
   * size, orientation or fog. It may throw, to keep what was typed.
   */
  function form({ types, words = {}, sees, scale = "5", units = "game units", submit = "Add a place", heading = null, main = false, describe = true, more = null, onSubmit }) {
    const name = el("input", { required: true, autocomplete: "off", maxLength: 100 });
    const description = el("textarea", { rows: 2 });
    // The game's kinds of place, named as the game does, with what they are
    const kindName = (t) => words[t]?.label ?? t.charAt(0).toUpperCase() + t.slice(1);
    const type = el("select", {}, ...types.map((t) => el("option", { value: t }, kindName(t))));
    // What the chosen kind is: its one line, and more on request. A kind
    // which says nothing leaves the general hint
    const general = el("p", { className: "hint" }, "The usual kind is somewhere the party can be, a room or a street. A game may offer others, such as a whole land to cross, with rules of their own.");
    const kindShort = el("p", { className: "hint kind-short", hidden: true });
    const kindHelp = el("details", { className: "kind-help", hidden: true }, el("summary", {}, "More about this kind"), el("p", { className: "hint" }));
    const kindSaid = () => {
      const said = words[type.value] ?? {};
      kindShort.textContent = said.short ?? "";
      kindShort.hidden = !said.short;
      kindHelp.querySelector("p").textContent = said.help ?? "";
      kindHelp.hidden = !said.help;
      kindHelp.open = false;
      general.hidden = Boolean(said.short || said.help);
    };
    type.onchange = kindSaid;
    const grid = el(
      "select",
      {},
      el("option", { value: "square" }, "Square"),
      el("option", { value: "hex" }, "Hex"),
      el("option", { value: "none" }, "None: no map"),
    );
    // A hex map needs its orientation, so it is asked, never left out
    const orientation = el(
      "select",
      {},
      el("option", { value: "flat" }, "Flat: a flat side at the top"),
      el("option", { value: "pointy" }, "Pointy: a corner at the top"),
    );
    const oriented = el("label", {}, "Hexes", orientation);
    const columns = el("input", { type: "number", min: 1, max: 200, value: 20, required: true });
    const rows = el("input", { type: "number", min: 1, max: 200, value: 15, required: true });
    const unit = el("input", { inputMode: "decimal", value: scale, required: true, size: 4 });
    const sized = el(
      "div",
      { className: "gd-row" },
      el("label", {}, "Columns", columns),
      el("label", {}, "Rows", rows),
      el("label", {}, `Scale, ${units} per cell`, unit),
    );
    // Where the game's creatures see, a place hides what the party cannot
    // see, unless the GM says otherwise
    const fog = el("input", { type: "checkbox", checked: true });
    const fogged = el(
      "label",
      { className: "gd-fog" },
      fog,
      " Hide what the party cannot see: rooms and what is in them are found by walking in",
    );
    const shown = () => {
      sized.hidden = grid.value === "none";
      oriented.hidden = grid.value !== "hex";
      fogged.hidden = grid.value === "none" || !sees;
    };
    grid.onchange = shown;
    const said = el("p", { className: "said error", role: "alert", hidden: true });
    const node = el(
      "form",
      {
        className: "gd-form",
        onsubmit: async (event) => {
          event.preventDefault();
          said.hidden = true;
          const mapped = grid.value !== "none";
          try {
            await onSubmit({
              name: name.value.trim(),
              description: description.value.trim(),
              type: type.value,
              grid: grid.value,
              orientation: grid.value === "hex" ? orientation.value : null,
              columns: mapped ? Number(columns.value) : null,
              rows: mapped ? Number(rows.value) : null,
              scale: mapped ? unit.value.trim() : null,
              fog: mapped && sees && fog.checked,
            });
            node.reset();
            unit.value = scale;
            shown();
            kindSaid();
          } catch (e) {
            said.textContent = e.message;
            said.hidden = false;
          }
        },
      },
      heading ? el("h3", {}, heading) : null,
      el("label", {}, "Name", name),
      describe ? el("label", {}, "What is seen there", description) : null,
      types.length > 1 ? el("label", {}, "Kind", type) : null,
      types.length > 1 ? general : null,
      types.length > 1 ? kindShort : null,
      types.length > 1 ? kindHelp : null,
      el("label", {}, "Map", grid),
      oriented,
      sized,
      fogged,
      more,
      said,
      el("button", { type: "submit", className: main ? "main" : "" }, submit),
    );
    shown();
    kindSaid();
    return { node, focus: () => name.focus() };
  }

  return { form };
})();
