// The page's entry (see The page and the module in docs/page/module.md). Each of its
// files is a module, which imports what it uses from the others; this one
// loads them all, in the order they were written to be read, then does what
// needs every one of them loaded, then starts the page. `model.js` alone is
// not a module, as it is also the model's SharedWorker (see The local model
// in docs/page/module.md), so `Model` is the page's one global.
// First, so it hears of any error as the rest load
import { connect as measuring, firstDrawn } from "./measure.js";
import "./picker.js";
import "./sheet.js";
import "./engine.js";
import "./creation.js";
import "./creationstate.js";
import "./creationpreview.js";
import "./creationsend.js";
import "./creationsteps.js";
import "./creationsheet.js";
import "./map.js";
import "./dice.js";
import "./graph.js";
import "./editor.js";
import "./hcltext.js";
import "./editorkinds.js";
import "./editorrules.js";
import "./editorform.js";
import "./designtext.js";
import "./designmap.js";
import "./designmarks.js";
import "./grants.js";
import "./blocks.js";
import "./rewards.js";
import "./encounters.js";
import "./encountertext.js";
import "./encountermap.js";
import "./encounterwizard.js";
import "./party.js";
import "./endings.js";
import "./recipes.js";
import "./places.js";
import "./designdraw.js";
import "./placestab.js";
import "./whereabouts.js";
import "./guide.js";
import "./workshop.js";
import "./workshopfiles.js";
import "./workshoptests.js";
import "./users.js";
import "./welcome.js";
import "./gm.js";
import { api, ask, session, start } from "./app.js";
import { account, link } from "./signin.js";
import { returnFromMaker } from "./library.js";
import "./world.js";
import "./actions.js";
import "./listen.js";
import "./dialogs.js";
import "./people.js";
import "./discord.js";
import "./safety.js";
import "./lists.js";
import "./explain.js";
import { markTyping, render } from "./play.js";
import "./table.js";
import "./entities.js";
import "./asks.js";
import "./askrequests.js";
import "./statuses.js";
import "./fights.js";
import "./panels.js";
import "./media.js";
import "./windows.js";

markTyping();
returnFromMaker();
// What a person waits for, and how the page fails, sent back by the model
measuring(link, () => session);

// Whether the page has started: drawn where it was going, or Safety and
// privacy first, for the tests to wait for
let ready = false;

// A way in for the page's tests and the browser's console, which modules
// otherwise keep to themselves: what is open, and the page's own calls.
window.charming = {
  get session() {
    return session;
  },
  get ready() {
    return ready;
  },
  get account() {
    return account;
  },
  link,
  api,
  ask,
  render,
};

start().then(() => {
  ready = true;
  firstDrawn();
});
