// Drawing lists of names, details and pictures, and statuses.
import { session } from "./app.js";
import { plainProse } from "./prose.js";
import { h } from "./vdom.js";

export function listLines(lists) {
  return lists.map((list) =>
    list.images?.length
      ? h(
        "div",
        { className: "card-list" },
        h("span", { className: "list-label" }, list.label),
        h("div", { className: "card-row" }, ...pictured(list)),
      )
      : h(
        "p",
        {},
        h("span", { className: "list-label" }, `${list.label}: `),
        ...(list.names.length ? listed(list) : ["none"]),
      )
  );
}

/** A list's cards as pictures, once each with how many there are. */
function pictured({ names, details = [], images }) {
  const counted = new Map();
  names.forEach((name, i) => {
    const seen = counted.get(name);
    counted.set(name, { count: (seen?.count ?? 0) + 1, detail: details[i] || "", image: images[i] });
  });
  const system = encodeURIComponent(session.summary.system);
  return [...counted].map(([name, { count, detail, image }]) =>
    h(
      "figure",
      { className: "game-card", title: detail },
      image ? h("img", { src: `art/${system}/${encodeURIComponent(image)}`, alt: "" }) : null,
      h("figcaption", {}, count > 1 ? `${name} ×${count}` : name),
    )
  );
}

/** A list's names, once each with how many there are, and what each is on
 * pointing at it. */
function listed({ names, details = [] }) {
  const counted = new Map();
  names.forEach((name, i) => {
    const seen = counted.get(name);
    counted.set(name, { count: (seen?.count ?? 0) + 1, detail: details[i] || "" });
  });
  return [...counted].flatMap(([name, { count, detail }], i) => [
    i > 0 ? ", " : null,
    h(
      "span",
      { className: detail ? "has-detail" : "", title: detail },
      count > 1 ? `${name} ×${count}` : name,
    ),
  ]);
}

/** A status in words: how many, for one which stacks, and how long is left
 *  if it ends by itself, e.g. "Bleeding 3" or "Blessed, 3 rounds left". */
function statusText(status) {
  const label = status.stacks ? `${status.label} ${status.stacks}` : status.label;
  if (status.left == null || status.left === undefined) {
    return label;
  }
  // In the game's larger units where it has them, "10 minutes", not 100 rounds
  if (status.left_text) {
    return `${label}, ${status.left_text} left`;
  }
  const unit = status.left === 1 ? status.unit : `${status.unit}s`;
  return `${label}, ${status.left} ${unit} left`;
}

/** A status's line, with its description on pointing at it. */
export function statusLine(status, ...rest) {
  return h("p", { className: "status-line", title: plainProse(status.description ?? "") }, statusText(status), ...rest);
}
