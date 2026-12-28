// A design's map drawn on in the workshop, with no world (see Drawing a
// design's maps in docs/page/gm-screen.md): the map tools Walls, Land, Areas
// and Light on a picture of the map as the map in a world draws it
// (`paintMap`), each stroke sent to the server as the GM's edit it is in a
// world (`POST /designs/{design}/maps/edit`), which makes it in a world in
// memory and answers the files it changes, so the design needs no party. The
// page sets those files as any edit of the design's text is, so Files, the
// blocks and the graph follow, and the workshop's own undo has them. It
// knows no game: it draws what the server sends, and sends a cell or a corner
// the designer chose.
import { encounterCreatures, creatureNames, placeMarks } from "./designmarks.js";
import { MapPanel } from "./map.js";
import { areaKey } from "./mappaint.js";
import { sendable, shapeOf, svg } from "./mapgeometry.js";
import { drawn } from "./mappictures.js";
import { keyNodes, mapKey } from "./mapkey.js";
import { toolHint } from "./maptoolbar.js";
import { looksOf } from "./maptiles.js";
import { addTriggerIn } from "./maptriggers.js";
import { Component, Dom, h, hbutton } from "./vdom.js";

// The widest the map is drawn, in CSS pixels, and the most it is enlarged
const WIDEST = 920;
const MOST = 3;

const TOOLS = [["walls", "Walls"], ["doors", "Doors"], ["land", "Land"], ["areas", "Areas"], ["triggers", "Triggers"], ["light", "Light"]];

const same = (a, b) => a && b && String(a[0]) === String(b[0]) && String(a[1]) === String(b[1]);

/** The cells of a dragged box, from the cell it began in and the point where
 * it began to the point where it is: a square map's are the cells from one
 * corner cell to the other, a hex map's those whose middles fall in it, and
 * the two its corners are in (see `boxCells` in mappaint.js). */
function boxCells(shape, kind, first, from, to) {
  const last = shape.at(to.x, to.y);
  if (!last) {
    return [first];
  }
  if (kind === "square") {
    const [c, r] = [[first[0], last[0]], [first[1], last[1]]].map((p) => p.map(Number));
    const cells = [];
    for (let y = Math.min(...r); y <= Math.max(...r); y++) {
      for (let x = Math.min(...c); x <= Math.max(...c); x++) {
        cells.push([String(x), String(y)]);
      }
    }
    return cells;
  }
  const [x0, x1] = [Math.min(from.x, to.x), Math.max(from.x, to.x)];
  const [y0, y1] = [Math.min(from.y, to.y), Math.max(from.y, to.y)];
  return shape.cells().filter((c) => {
    const { x, y } = shape.centre(c);
    return (x >= x0 && x <= x1 && y >= y0 && y <= y1) || same(c, first) || same(c, last);
  });
}

/** Each stretch of a wall as two corners of the drawing. */
function stretchesOf(shape, wall) {
  if (wall.edges) {
    return wall.edges.map((e) => shape.edge(e));
  }
  const corners = (wall.points ?? []).map(shape.corner);
  return corners.slice(1).map((to, i) => [corners[i], to]);
}

/** The panel: `ctx` is the Places and maps tab's (see `PlacesTab`), `entry`
 * the map as `GET /designs/{design}/maps` gives it, `{ key, name, map }`. */
export class DrawPanel extends Component {
  tool = "walls";
  stops = ["move", "senses"];
  look = "";
  how = "brush";
  land = { name: "", color: "#6b5a3a", off: false };
  area = { label: "", hidden: false, off: false };
  ambient = null;
  // What the Doors tool puts: a kind of the game's by its place in the list, and a name; the kinds, once they have come
  door = { kind: 0, name: "" };
  doorKinds = null;
  // A run of walls: the corner it has got to, the wall it began on, and whether it has drawn one
  run = { from: null, startWall: null, drawn: false };
  // The cells being swept over, and where the sweep began
  sweep = null;
  said = "";
  failed = false;
  // The files each stroke changed, to take back or do again with Undo and Redo
  done = [];
  undone = [];
  queue = Promise.resolve();
  busy = 0;
  canvas = null;
  canvasOf = null;
  surface = null;
  surfaceFor = null;
  stage = null;
  // Who and what is there (see `designmarks.js`): the map as last read which
  // the triggers were asked for, and what came; what the creatures are
  // called, how often that was asked, and whether it is to be asked again;
  // and the encounters' creatures as last worked out from the design's text
  triggersFor = null;
  triggers = [];
  names = null;
  namesAsked = 0;
  namesDue = true;
  drawing = false;
  creatures = { from: null, list: [] };

  componentDidMount() {
    this.said = this.hint();
    this.forceUpdate();
    this.stage?.scrollIntoView?.({ block: "nearest" });
    this.follow();
  }

  componentDidUpdate() {
    this.follow();
  }

  /** The creatures of the encounters here, as the design's text says now:
   * worked out again only when a file of it has changed. */
  here() {
    const { ctx, entry } = this.props;
    const from = JSON.stringify([entry.key, ctx.files()]);
    if (this.creatures.from !== from) {
      this.creatures = { from, list: encounterCreatures(ctx, entry.key) };
    }
    return this.creatures.list;
  }

  /** Reads the map's triggers, once for each reading of the map, so they
   * follow the design as its walls do, and what the creatures here are
   * called, if any are: once, and again as the tab is come back to, but not
   * after a stroke, which renames nobody, as the server lists every kind of
   * creature to answer it. What cannot be read is left as it was: the design
   * has errors, as the panel says. */
  follow() {
    const { ctx, entry } = this.props;
    const { map } = entry;
    const take = (answer, wanted, keep) =>
      answer.then(
        (read) => {
          if (wanted()) {
            keep(read);
            this.forceUpdate();
          }
        },
        () => {},
      );
    if (this.triggersFor !== map) {
      this.namesDue ||= !this.drawing;
      this.triggersFor = map;
      take(
        ctx.api(`/designs/${ctx.id()}/maps/${entry.key}/triggers`),
        () => this.triggersFor === map,
        (read) => (this.triggers = MapPanel.points(read).triggers),
      );
    }
    if (this.namesDue && this.here().length) {
      this.namesDue = false;
      const asked = ++this.namesAsked;
      take(creatureNames(ctx), () => this.namesAsked === asked, (read) => (this.names = read));
    }
  }

  /** What the hints need to know of this map, which is not the one in hand. */
  using() {
    return { grid: this.props.entry.map.grid, how: this.how, kind: "terrain" };
  }

  /** What a tool says as it is chosen, as the map's toolbar says it; the Doors
   * tool, here, has no circle to drag. */
  hint(tool = this.tool) {
    if (tool === "doors") {
      return "Choose a door, then click beside a cell's side to put it there, in any wall. Click a door to take it up.";
    }
    if (tool === "triggers") {
      return "Click a cell, or drag over cells, to add a trigger on them: when it goes off, what it does and who sets it off. One around a token is made in a world.";
    }
    return toolHint(tool, this.using());
  }

  say(text, failed = false) {
    this.said = text;
    this.failed = failed;
    this.forceUpdate();
  }

  choose(tool) {
    this.tool = tool;
    this.endRun();
    this.sweep = null;
    this.say(this.hint(tool));
    if (tool === "doors" && !this.doorKinds) {
      this.loadDoorKinds();
    }
  }

  /** What the game can put along a line, as a world's catalogue says. */
  async loadDoorKinds() {
    const { ctx } = this.props;
    this.doorKinds = [];
    try {
      this.doorKinds = (await ctx.api(`/designs/${ctx.id()}/maps/doors`)).barriers ?? [];
    } catch (e) {
      this.doorKinds = null;
      this.say(e.message ?? String(e), true);
      return;
    }
    this.forceUpdate();
  }

  /** A click with the Doors tool puts the door chosen on the side of the cell
   * nearest it, taking any wall there out from under it; on a door, takes
   * it up (see `doorAt` in mapdoors.js). */
  doorsDown(shape, event, at) {
    const { map } = this.props.entry;
    const hit = event.target.closest?.("[data-door]");
    if (hit) {
      this.edit({ kind: "unplace", entity: Number(hit.dataset.door) });
      return;
    }
    const kind = (this.doorKinds ?? [])[this.door.kind];
    if (!kind) {
      this.say(this.doorKinds ? "This game has nothing to put along a wall." : "Choose a door first.");
      return;
    }
    const line = map.grid.kind === "hex"
      ? (() => {
          const edge = shape.edgeNear(at.x, at.y);
          return edge ? { edges: [edge] } : null;
        })()
      : (() => {
          const side = shape.sideNear?.(at.x, at.y);
          return side ? { points: side } : null;
        })();
    if (!line) {
      return;
    }
    const name = this.door.name.trim() || kind.label;
    const made = kind.definition ? { definition: kind.definition } : { entity_type: kind.type };
    this.edit({ kind: "barrier", new: { name, ...made }, map: map.id, ...line, clear_walls: true });
  }

  endRun() {
    this.run = { from: null, startWall: null, drawn: false };
    this.rubber = null;
  }

  /** Sends an edit and takes the files it changes into the design, one at a
   * time, in order. */
  edit(body) {
    const { ctx, entry } = this.props;
    const sent = this.queue.then(async () => {
      this.busy += 1;
      this.forceUpdate();
      try {
        if (!(await ctx.keep())) {
          return { kind: "rejected", reason: "The design could not be kept." };
        }
        const answer = await ctx.api(`/designs/${ctx.id()}/maps/edit`, null, {
          method: "POST",
          body: sendable({ revision: ctx.revision(), map: entry.key, edit: body }),
        });
        if (answer.outcome?.kind !== "accepted") {
          this.say(answer.outcome?.reason ?? "The edit was not made.", true);
          return answer.outcome ?? { kind: "rejected", reason: "The edit was not made." };
        }
        const paths = Object.keys(answer.files);
        if (!paths.length) {
          this.say("That changes nothing: the design's map is as it was.");
          return answer.outcome;
        }
        for (const [path, text] of Object.entries(answer.files)) {
          // Its text as it was is the history's first, to go back to
          ctx.history(path);
          ctx.setFile(path, text);
        }
        this.done.push(paths);
        this.undone = [];
        await this.reread();
        this.say(this.hint());
        return answer.outcome;
      } catch (e) {
        this.say(e.message ?? String(e), true);
        return { kind: "rejected", reason: e.message ?? String(e) };
      } finally {
        this.busy -= 1;
        this.forceUpdate();
      }
    });
    this.queue = sent;
    return sent;
  }

  /** Keeps the files, and reads the map again, as the design now says it. */
  async reread() {
    const { ctx } = this.props;
    await ctx.keep();
    await ctx.readMaps();
    this.drawing = true;
    ctx.redraw?.();
    this.drawing = false;
  }

  /** Takes back the last stroke, or does the last one taken back again, in the
   * files it changed (the workshop's own undo, a file at a time). */
  step(by) {
    const { ctx } = this.props;
    const from = by < 0 ? this.done : this.undone;
    const to = by < 0 ? this.undone : this.done;
    const paths = from.pop();
    if (!paths) {
      this.say(by < 0 ? "Nothing to undo." : "Nothing to redo.");
      return null;
    }
    to.push(paths);
    for (const path of paths) {
      ctx.undoFile(path, by);
    }
    this.endRun();
    return this.reread().then(() => this.say(by < 0 ? "Undone." : "Done again."));
  }

  /** The point of the drawing a pointer is at. */
  point(event) {
    const m = this.surface?.getScreenCTM();
    return m ? new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse()) : null;
  }

  wallsDown(shape, event, at) {
    const { map } = this.props.entry;
    const hit = event.target.closest?.("[data-wall]");
    const onWall = hit ? Number(hit.dataset.wall) : null;
    const edit = (body) => this.edit({ kind: "wall", map: map.id, ...body });
    if (map.grid.kind === "hex") {
      if (onWall != null) {
        edit({ remove: onWall });
        return;
      }
      const near = shape.edgeNear(at.x, at.y);
      if (near) {
        edit({ add: { edges: [near], stops: this.stops, look: this.lookOf(map) } });
      }
      return;
    }
    const corner = shape.cornerNear(at.x, at.y);
    const { from, startWall } = this.run;
    // A wall can start on another, as at a T, so a click on a wall starts a run
    // there; a second in the same place, before anything is drawn, removes the wall
    if (startWall != null && from && !this.run.drawn && same(from, corner)) {
      this.endRun();
      this.say(this.hint("walls"));
      edit({ remove: startWall });
      return;
    }
    this.run.from = corner;
    this.rubber = null;
    if (!from) {
      this.run.drawn = false;
      this.run.startWall = onWall;
      if (onWall != null) {
        this.say("Click another corner to draw a wall from here, or here again to remove the wall.");
      } else {
        this.forceUpdate();
      }
      return;
    }
    if (same(from, corner)) {
      return;
    }
    this.run.drawn = true;
    this.run.startWall = null;
    this.say(this.hint("walls"));
    edit({ add: { points: [from, corner], stops: this.stops, look: this.lookOf(map) } });
  }

  /** The look a new wall is drawn with, if one of the map's sets has it. */
  lookOf(map) {
    return looksOf(map).some((l) => l.name === this.look) ? this.look : undefined;
  }

  down = (event) => {
    const { map } = this.props.entry;
    const shape = shapeOf(map.grid);
    const at = this.point(event);
    if (!shape || !at || event.button > 0) {
      return;
    }
    this.surface.focus?.({ preventScroll: true });
    if (this.tool === "walls") {
      this.wallsDown(shape, event, at);
    } else if (this.tool === "doors") {
      this.doorsDown(shape, event, at);
    } else if (this.tool === "land" || this.tool === "areas" || this.tool === "triggers") {
      const first = shape.at(at.x, at.y);
      if (first) {
        this.sweep = { first, from: at, cells: [first] };
        this.surface.setPointerCapture?.(event.pointerId);
        event.preventDefault();
        this.forceUpdate();
      }
    }
  };

  move = (event) => {
    const { map } = this.props.entry;
    const shape = shapeOf(map.grid);
    const at = this.point(event);
    if (!shape || !at) {
      return;
    }
    if (this.tool === "walls" && this.run.from && map.grid.kind !== "hex") {
      const corner = shape.cornerNear(at.x, at.y);
      if (!same(corner, this.rubber)) {
        this.rubber = corner;
        this.forceUpdate();
      }
    }
    if (this.sweep) {
      const cell = shape.at(at.x, at.y);
      if (this.how === "box") {
        this.sweep.cells = boxCells(shape, map.grid.kind, this.sweep.first, this.sweep.from, at);
        this.forceUpdate();
      } else if (cell && !this.sweep.cells.some((c) => same(c, cell))) {
        this.sweep.cells = [...this.sweep.cells, cell];
        this.forceUpdate();
      }
    }
  };

  up = () => {
    const sweep = this.sweep;
    if (!sweep) {
      return;
    }
    this.sweep = null;
    this.paint(sweep.cells);
    this.forceUpdate();
  };

  keys = (event) => {
    if (event.key === "Escape") {
      this.endRun();
      this.sweep = null;
      this.forceUpdate();
    }
  };

  /** Add a trigger on the cells swept, or on an area which holds the first of
   * them: the form is the map's own (`maptriggers.js`), its offers worked out
   * from the design alone, and it writes through this panel's edits, so the
   * trigger is in the design's `map` block, with Undo. */
  addTrigger(cells) {
    const { ctx, entry } = this.props;
    const { map } = entry;
    const [first] = cells;
    const places = [];
    const spot = cells.length === 1 ? `the spot at ${first[0]}, ${first[1]}` : `${cells.length} cells from ${first[0]}, ${first[1]}`;
    places.push({ label: cells.length === 1 ? `This cell (${first[0]}, ${first[1]})` : `These ${cells.length} cells`, add: { cells }, name: spot });
    (map.regions ?? [])
      .filter((r) => (r.cells ?? []).some((c) => same(c, first)))
      .forEach((r) => places.push({ label: r.label || r.name, add: { region: r.name }, name: r.label || r.name }));
    return addTriggerIn(
      {
        map: () => map,
        offers: async () => (await ctx.api(`/designs/${ctx.id()}/maps/${entry.key}/triggers`)).offers,
        send: (body) => this.edit({ kind: "trigger", map: map.id, ...body }),
        problem: (text) => this.say(text, true),
        say: (text) => this.say(text),
      },
      places,
    );
  }

  /** A stroke of the Land or Areas tool, as `paintCellsNow` in mappaint.js makes it. */
  paint(cells) {
    const { map } = this.props.entry;
    if (!cells.length) {
      return;
    }
    if (this.tool === "triggers") {
      this.addTrigger(cells);
      return;
    }
    if (this.tool === "land") {
      const name = this.land.name.trim();
      if (!name) {
        this.say("Give it a name first.");
        return;
      }
      this.edit({ kind: "paint", map: map.id, terrain: name, label: name, color: this.land.color, cells, on: !this.land.off });
      return;
    }
    const typed = this.area.label.trim();
    if (!typed) {
      this.say("Give it a name first.");
      return;
    }
    // An area is typed by its label: the one it is, or a new one, keyed from it
    const regions = map.regions ?? [];
    const key = areaKey(typed, regions);
    const had = regions.find((r) => r.name === key)?.cells ?? [];
    const off = this.area.off;
    const kept = had.filter((c) => !off || !cells.some((d) => same(c, d)));
    const added = off ? [] : cells.filter((c) => !had.some((d) => same(c, d)));
    const label = regions.find((r) => r.name === key)?.label || typed;
    this.edit({ kind: "region", map: map.id, name: key, label, visible: !this.area.hidden, cells: [...kept, ...added] });
  }

  removeArea() {
    const { map } = this.props.entry;
    const typed = this.area.label.trim();
    const name = typed ? areaKey(typed, map.regions ?? []) : "";
    if ((map.regions ?? []).some((r) => r.name === name)) {
      this.edit({ kind: "region", map: map.id, name, remove: true });
    } else {
      this.say("Give the name of an area on this map.");
    }
  }

  /** The map's picture, drawn again when the map read is another. */
  picture() {
    const { map } = this.props.entry;
    if (this.canvasOf !== map) {
      this.canvas = drawn(map, WIDEST, MOST);
      this.canvasOf = map;
      if (this.canvas) {
        this.canvas.style.width = `${this.canvas.dataset.width}px`;
        this.canvas.style.maxWidth = "100%";
      }
    }
    return this.canvas;
  }

  /** The drawing laid over the picture, for the pointer and what is being
   * drawn. The element stays while the grid does, so it keeps the focus the
   * keys need; what it holds is drawn again each time. */
  overlay(shape) {
    const { map } = this.props.entry;
    const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
    const grid = JSON.stringify(map.grid);
    if (!this.surface || this.surfaceFor !== grid) {
      const drawing = svg("svg", { class: "dd-surface", viewBox: `0 0 ${shape.width} ${shape.height}`, tabindex: "0", role: "application" });
      drawing.addEventListener("pointerdown", this.down);
      drawing.addEventListener("pointermove", this.move);
      drawing.addEventListener("pointerup", this.up);
      drawing.addEventListener("keydown", this.keys);
      this.surface = drawing;
      this.surfaceFor = grid;
    }
    const drawing = this.surface;
    drawing.setAttribute("aria-label", `Drawing on ${this.props.entry.name}`);
    drawing.dataset.tool = this.tool;
    // Who and what is there goes under all the pointer's own, so a wall or a
    // door on it is still the one clicked
    const parts = placeMarks(shape, this.here(), this.triggers, this.names);
    // Each wall, wide and unseen, to point at
    if (this.tool === "walls") {
      (map.walls ?? []).forEach((wall) => {
        for (const [a, b] of stretchesOf(shape, wall)) {
          parts.push(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "dd-wall-hit", "data-wall": wall.id }));
        }
      });
      if (this.run.from) {
        const c = shape.corner(this.run.from);
        parts.push(svg("circle", { cx: c.x, cy: c.y, r: shape.unitWidth * 0.12, class: "dd-run-start" }));
        if (this.rubber && !same(this.rubber, this.run.from)) {
          const [a, b] = [this.run.from, this.rubber].map(shape.corner);
          parts.push(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "dd-run" }));
        }
      }
    }
    if (this.tool === "doors") {
      (map.barriers ?? []).forEach((door) => {
        for (const [a, b] of stretchesOf(shape, door)) {
          parts.push(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "dd-wall-hit", "data-door": door.id }));
        }
      });
    }
    if (this.sweep) {
      for (const at of this.sweep.cells) {
        parts.push(svg("polygon", { points: outline(at), class: "dd-covered" }));
      }
    }
    drawing.replaceChildren(...parts);
    return drawing;
  }

  field(label, control) {
    return h("label", { className: "map-option" }, label, control);
  }

  options() {
    const { map } = this.props.entry;
    if (this.tool === "walls") {
      const looks = looksOf(map);
      return [
        this.field(
          "A wall stops",
          h(
            "select",
            { value: JSON.stringify(this.stops), onchange: (e) => (this.stops = JSON.parse(e.target.value)) },
            h("option", { value: '["move","senses"]' }, "Movement and sight"),
            h("option", { value: '["move"]' }, "Movement only"),
            h("option", { value: '["senses"]' }, "Sight only"),
          ),
        ),
        looks.length
          ? this.field(
              "Look",
              h(
                "select",
                { "aria-label": "Look", value: this.look, onchange: (e) => (this.look = e.target.value) },
                h("option", { value: "" }, map.wall_look ? "As the map's walls" : "Plain"),
                ...looks.map((l) => h("option", { value: l.name }, l.label)),
              ),
            )
          : null,
      ];
    }
    if (this.tool === "doors") {
      const kinds = this.doorKinds ?? [];
      return [
        this.doorKinds === null || this.doorKinds.length
          ? this.field(
              "Door",
              h(
                "select",
                { "aria-label": "Door", value: String(this.door.kind), onchange: (e) => (this.door.kind = Number(e.target.value)) },
                ...(kinds.length ? kinds.map((k, i) => h("option", { value: String(i) }, k.label)) : [h("option", { value: "0" }, "Loading…")]),
              ),
            )
          : h("p", { className: "hint" }, "This game has nothing to put along a wall."),
        this.field("Called", h("input", { type: "text", value: this.door.name, oninput: (e) => (this.door.name = e.target.value) })),
      ];
    }
    if (this.tool === "land" || this.tool === "areas" || this.tool === "triggers") {
      const hows = map.grid.kind === "measured" ? [] : ["brush", "box"];
      const how = hows.length
        ? this.field(
            "How",
            h(
              "select",
              {
                value: this.how,
                onchange: (e) => {
                  this.how = e.target.value;
                  this.say(this.hint());
                },
              },
              ...hows.map((x) => h("option", { value: x }, { brush: "Brush", box: "Box" }[x])),
            ),
          )
        : null;
      if (this.tool === "land") {
        return [
          how,
          this.field("Land", h("input", { type: "text", list: "dd-land-names", value: this.land.name, oninput: (e) => (this.land.name = e.target.value) })),
          h("datalist", { id: "dd-land-names" }, ...(map.terrain ?? []).map((t) => h("option", { value: t.name }))),
          this.field("Colour", h("input", { type: "color", value: this.land.color, oninput: (e) => (this.land.color = e.target.value) })),
          this.field("Rub out", h("input", { type: "checkbox", checked: this.land.off, onchange: (e) => (this.land.off = e.target.checked) })),
        ];
      }
      if (this.tool === "triggers") {
        return [how];
      }
      return [
        how,
        this.field("Area", h("input", { type: "text", list: "dd-area-names", value: this.area.label, oninput: (e) => (this.area.label = e.target.value) })),
        h("datalist", { id: "dd-area-names" }, ...(map.regions ?? []).map((r) => h("option", { value: r.label || r.name }))),
        this.field("GM only", h("input", { type: "checkbox", checked: this.area.hidden, onchange: (e) => (this.area.hidden = e.target.checked) })),
        this.field("Rub out", h("input", { type: "checkbox", checked: this.area.off, onchange: (e) => (this.area.off = e.target.checked) })),
        hbutton("Remove area", () => this.removeArea()),
      ];
    }
    // Light
    const level = this.ambient ?? String(map.ambient ?? "2");
    return [
      h("p", { className: "hint" }, "How bright the map is where no light of its own shines: 0 is dark and a higher number is brighter. The game says what each level means."),
      this.field("Ambient light", h("input", { type: "number", min: "0", step: "1", value: level, oninput: (e) => (this.ambient = e.target.value) })),
      hbutton("Set", () => this.edit({ kind: "map", map: map.id, set: { ambient: this.ambient ?? level } })),
    ];
  }

  render() {
    const { entry, onClose, stale } = this.props;
    const shape = shapeOf(entry.map.grid);
    const picture = shape ? this.picture() : null;
    const measured = entry.map.grid.kind === "measured";
    const key = keyNodes(mapKey(entry.map), h);
    const marked = [
      shape && this.here().length ? "Numbered: the creatures of the encounters here, where they start, by their number in their encounter." : null,
      shape && this.triggers.some((t) => t.cells.length) ? "Shaded, with a pin: a trigger's cells." : null,
    ].filter(Boolean);
    return h(
      "section",
      { className: "dd-panel", "aria-label": `Draw on ${entry.name}`, ref: (node) => (this.stage = node) },
      h("h3", null, `Draw on ${entry.name}`),
      h(
        "p",
        { className: "hint" },
        "Each stroke is written into the design's map at once, as the other forms write, with Undo. No test world is made. Draw the maps, beside it, makes one to walk the map in.",
      ),
      stale ? h("p", { className: "said error", role: "status" }, "The design has errors, so its maps cannot be read again until it has none: what is drawn here is as last read.") : null,
      h(
        "div",
        { className: "dd-tools", role: "toolbar", "aria-label": "Map tools" },
        ...TOOLS.map(([name, label]) =>
          h("button", { type: "button", className: this.tool === name ? "small active" : "small", "aria-pressed": this.tool === name ? "true" : "false", onclick: () => this.choose(name) }, label),
        ),
        hbutton("Undo", () => this.step(-1), "small"),
        hbutton("Redo", () => this.step(1), "small"),
        hbutton("Done drawing", onClose, "small"),
      ),
      h("div", { className: "dd-options" }, ...this.options()),
      h("p", { className: this.failed ? "said error" : "said", role: "status" }, this.busy ? "Writing it into the design…" : this.said),
      measured && (this.tool === "land" || this.tool === "areas" || this.tool === "triggers")
        ? h("p", { className: "hint" }, "A measured map has no cells to paint here: its land, areas and triggers are made in a test world (Draw the maps).")
        : null,
      picture && shape
        ? h("div", { className: "dd-stage" }, h(Dom, { node: picture }), h(Dom, { node: this.overlay(shape) }))
        : h("p", { className: "hint" }, `${entry.name} has no grid to draw on.`),
      marked.length ? h("p", { className: "hint dd-marked" }, `${marked.join(" ")} Point at one for its name.`) : null,
      key ? h("p", { className: "hint dd-key" }, ...key.flatMap((n, i) => [i ? ". " : "", n])) : null,
    );
  }
}
