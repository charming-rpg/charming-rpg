// Drawing with Preact (see Drawing with Preact in docs/page/module.md): a part of the
// page is described, and Preact makes the page so, keeping each element
// which is still there, so the focus, what is typed in a field and how far
// a part is scrolled stay as they were, with nothing put back by hand. `h`
// takes what `el` takes. A part which draws itself, as the map does, goes
// into a description by `Dom`; a description goes into a part drawn by `el`
// by `nodes`.
import { Component, Fragment, cloneElement, h, render } from "preact";

export { Component, Fragment, cloneElement, h, render };

/** A button, as `button` makes one. */
export function hbutton(text, onclick, className = "") {
  return h("button", { type: "button", onclick, className }, text);
}

/** A description with a key, which says what it is among its neighbours, so
 * a list drawn again keeps each element for what it is, not its place. */
export function keyed(vnode, key) {
  return vnode && cloneElement(vnode, { key });
}

/** Keys for items by what each is, a repeated one counted, so they are
 * unique among neighbours. */
export function keysOf(names) {
  const seen = new Map();
  return names.map((name) => {
    const n = seen.get(name) ?? 0;
    seen.set(name, n + 1);
    return n ? `${name}#${n}` : name;
  });
}

/** A description named for a screen reader, as `named` names an element. */
export function hnamed(vnode, label) {
  return cloneElement(vnode, { "aria-label": label });
}

/** An element which draws itself, such as the map, in a description: put
 * in a box of its own, and left alone while it is the same element, so
 * what it keeps stays. */
export function Dom({ node, hidden }) {
  return h("div", {
    className: "dom",
    hidden: hidden ?? false,
    ref: (box) => {
      if (box && (box.firstChild !== node || box.childNodes.length !== 1)) {
        box.replaceChildren(node);
      }
    },
  });
}

/** A description made elements, for a part of the page drawn by `el`. */
export function nodes(...vnodes) {
  const box = document.createElement("div");
  render(h(Fragment, null, ...vnodes), box);
  return [...box.childNodes];
}

/** A `ref` which makes a `details` as open or shut as it is drawn, whatever
 * its reader has done to it since: Preact sets a prop only where it changed
 * from the last description, not from the element, so one closed by hand
 * and drawn open again, as before, would stay shut. */
export function opened(open) {
  return (node) => {
    if (node && node.open !== open) {
      node.open = open;
    }
  };
}
