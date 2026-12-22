// The engine in the browser, which the map previews moves with (see Map previews in docs/page/maps.md).
import { Engine } from "./engine.js";
import { points } from "./mapgeometry.js";
import { state } from "./mapstate.js";

// The engine in the browser (see Map previews in docs/page/maps.md). It is given only
// what the server sent, and everything it answers can also be asked of the
// server, which is what happens if it cannot be loaded.

export const engine = {
  exports: null,
  loading: false,
  given: null,

  /** Fetches it, as a map is shown, until it has it. */
  async load() {
    if (this.exports || this.loading) {
      return;
    }
    this.loading = true;
    try {
      this.exports = await Engine.load("maps");
    } finally {
      this.loading = false;
    }
    if (this.exports) {
      this.give(state.map);
    }
  },

  /** Tells it the map: the answer to `GET /maps/{map}`, and nothing else. */
  give(model) {
    if (!this.exports || !model) {
      return;
    }
    const text = JSON.stringify(model);
    if (text !== this.given) {
      this.given = this.exports.load_map(...Engine.write(this.exports, text)) === 1 ? text : null;
    }
  },

  /** Asks it something. `null` sends the page to the server. */
  ask(name, asked) {
    if (!this.exports || this.given == null) {
      return null;
    }
    return points(Engine.ask(this.exports, name, asked));
  },
};
