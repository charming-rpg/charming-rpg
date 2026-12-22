// The window long text opens in: the blocks' prose, the Editor's forms and the
// Structure view all open this one, so a GM who writes an encounter's
// read-aloud meets the same box wherever they write it.
import { show } from "./dialogs.js";
import { Component, Fragment, h, hbutton, hnamed } from "./vdom.js";

/**
 * What a text says in the window which opens to read and write it: the
 * text as it is typed, so Done gives it back as one change. It is drawn into
 * the dialog, which `show` keeps apart from the page behind.
 */
class ProseWindow extends Component {
  state = { text: this.props.text };

  render({ what, raw, help, onready, done }, { text }) {
    return h(
      Fragment,
      null,
      help ? h("p", { className: "hint" }, help) : null,
      raw ? h("p", { className: "hint" }, "Written as the language writes it, as it works values out.") : null,
      hnamed(
        h("textarea", {
          className: "blk-prose-window",
          rows: 12,
          spellcheck: !raw,
          value: text,
          oninput: (event) => this.setState({ text: event.target.value }),
          ref: (area) => area && onready(area),
        }),
        `${what}, in its window`,
      ),
      h(
        "div",
        { className: "buttons" },
        hbutton("Done", () => done(text), "main"),
        hbutton("Cancel", () => document.getElementById("dialog").close()),
      ),
    );
  }
}

/** Opens the window on `text`: `what` names it ("read_aloud of encounter
 * goblin_rush"), `raw` says it is written as the language writes it, `help`
 * is the field's help. `done` is given the text when Done is pressed, after
 * the window has closed. Cancel and Escape leave it as it was. */
export function openProse({ title, what, raw = false, help, text, done }) {
  const dialog = document.getElementById("dialog");
  let area = null;
  show(
    title ?? what,
    h(ProseWindow, {
      what,
      raw,
      help,
      text,
      onready: (node) => (area = node),
      done: (written) => {
        dialog.close();
        done(written);
      },
    }),
  );
  area?.focus();
}

/** The shape of a block of a file, from where it stands: `path` is the
 * blocks from the file's top to it, each `{ident, labels}`. An effect's by
 * its kind; at the top, the shape of its type there; inside another, the one
 * its parent's shape says it takes. Undefined where there is none. */
export function shapeAt(shapes, path) {
  let shape;
  path.forEach((b, i) => {
    if (b.ident === "effect") {
      shape = shapes.find((s) => s.ident === "effect" && s.kind === b.labels[0]);
    } else if (i === 0) {
      shape = shapes.find((s) => s.top && s.ident === b.ident);
    } else {
      const child = shape?.children?.find((c) => c.ident === b.ident);
      shape = child?.shape ? shapes.find((s) => s.id === child.shape) : undefined;
    }
  });
  return shape;
}
