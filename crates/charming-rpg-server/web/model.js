// The local model (see The local model in docs/page/module.md): one for each browser,
// in a SharedWorker which every window of the page shares, or in the window
// where a browser has none. It is the only part of the page which talks to
// the API: it knows who is signed in, so only it refreshes, and a refresh
// token is used once; it follows each world's notices once, however many windows show
// it; and what several windows ask for at once, it asks for once. Windows
// talk to it by messages alone, so each side can be tested alone. It never
// works out a game's result: the server stays the only truth.
"use strict";

const Model = (() => {
  // Relative to the page's `<base>`, or in a shared worker to where its
  // script is, which is the same place.
  const API = "api/v1";
  // How long to wait before listening to a world again, the first time, then
  // doubled each time it fails, up to the most, each wait cut by up to a half
  // at random so windows do not all come back at once. Hearing from the server
  // starts it again.
  const RECONNECT_MS = 2000;
  const RECONNECT_MOST_MS = 30000;
  // A stream is cut if nothing comes on it, not even the keep-alive the
  // server sends every 15 seconds: three missed.
  const IDLE_MS = 45000;
  // How long to wait before sending again a request whose answer was lost,
  // each time: four tries in all, over about two seconds.
  const RETRY_WAITS_MS = [200, 600, 1200];
  // How many of a world's last notices are kept, for a window which follows
  // it after they came.
  const KEPT_NOTICES = 100;
  // How long a window waits for the shared model to answer before running
  // one of its own, as when the worker cannot start.
  const HELLO_MS = 3000;
  // How long a request waits for the server before it is given up and, as any
  // whose answer is lost, sent again: a connection half open answers nothing
  // and is never closed. A picture, a zip or an export, which may be large,
  // waits longer.
  const REQUEST_MS = 20000;
  const BULK_MS = 60000;
  // How long a window waits for the model to answer a call, more than all
  // the tries of a request, so a model which has died does not leave it
  // waiting for ever.
  const CALL_MS = 100000;
  const CALL_BULK_MS = 300000;
  // How long a model which found its refresh token spent waits to hear from
  // another model of the browser, which may have used it first and has the
  // new one.
  const OTHERS_MS = 600;
  // How often a model with a window open renews the session without being
  // asked, so a sign-in the provider will not renew is found out while the
  // session still has most of its hour to run, and said (see Warned before
  // it runs out in docs/server/signing-in.md)
  const RENEW_EVERY_MS = 30 * 60 * 1000;
  // Where a window is told to keep its own model, to debug it, or for a test
  // which watches the page's requests, as a worker's cannot be.
  const WHERE = "charming.model";
  // What the page measured, and how it failed, is sent back this long after
  // the first of it, so at most twice a minute, and as a window is put out
  // of sight or goes, though not again within a few seconds (see What the
  // page measures in docs/page/module.md).
  const MEASURES_MS = 30000;
  const MEASURES_AGAIN_MS = 5000;
  // The most a batch holds, of which failures, each with how many times it
  // came; and the most kept to send, beyond which more are dropped.
  const MEASURES_BATCH = 100;
  const FAILURES_BATCH = 20;
  const MEASURES_KEPT = 300;
  // Sent with every request, so the server knows it is the page's: a
  // request the page's cookie signs in which may change something needs it,
  // as a form on another site cannot send it (see Sessions in cookies in
  // docs/server/signing-in.md).
  const FROM_PAGE = { "Charming-Page": "1" };

  // The page's one Trusted Types policy (see The page's security policy in
  // docs/page/module.md): the address of a worker, from the page's own scripts alone.
  // The page puts no HTML into an element, so it makes none. In a worker,
  // or a browser without Trusted Types, an address is used as it is.
  const scripts =
    typeof document !== "undefined" && typeof trustedTypes !== "undefined"
      ? trustedTypes.createPolicy("charming", {
          createScriptURL(at) {
            const url = new URL(at, document.baseURI);
            if (url.origin !== location.origin || !url.pathname.endsWith(".js")) {
              throw new TypeError(`${at} is not one of Charming's own scripts.`);
            }
            return url.href;
          },
        })
      : null;

  /** The address of one of the page's own scripts, to start a worker with. */
  function scriptUrl(at) {
    return scripts ? scripts.createScriptURL(at) : at;
  }

  /** A nonce for a request which changes something: 32 hex digits, from
   * `getRandomValues`, as `randomUUID` is for secure contexts alone, and the
   * page may be on plain HTTP. */
  function newNonce() {
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }

  /** What the page measured, as a batch to send (see What the page sends
   * in docs/server/api-server.md): each kept thing, `{ item, times }`, in its list, with
   * the page's time now, by which the server puts the page's times on its
   * own clock, and `sender`, the page's own id. */
  function batchOf(kept, sender) {
    const batch = { failures: [], waits: [], long_tasks: [], loads: [], now: Date.now(), sender };
    for (const { item, times } of kept) {
      if (item.failure) {
        const { failure: kind, level, message, at, trace } = item;
        batch.failures.push({ kind, level, message, at, trace, times });
      } else if (item.wait) {
        const { wait: kind, ms, trace, span, start, parts } = item;
        batch.waits.push({ kind, ms, trace, span, start, parts });
      } else if (item.long_task) {
        const { long_task: screen, ms, by, script, trace, parent, span, start } = item;
        batch.long_tasks.push({ screen, ms, by, script, trace, parent, span, start });
      } else if (item.load !== undefined) {
        batch.loads.push({ ms: item.load });
      }
    }
    return batch;
  }

  /** The same failure again is one, with how many times it came. */
  const failureKey = (item) =>
    item?.failure ? JSON.stringify([item.failure, item.level, item.message, item.at ?? null]) : null;

  /** Sends a batch of measures as `account`, by its cookie, or with the
   * last world's token, and gives the answer, or throws. With `going`, it is
   * kept alive, so it arrives though the page goes. */
  function postMeasures(batch, account, worldToken, going, ms) {
    const token = account ? null : worldToken?.token;
    const path = account || !worldToken ? "/telemetry" : `${worldToken.path}/telemetry`;
    const headers = { "Content-Type": "application/json", ...FROM_PAGE };
    if (token) {
      headers.Authorization = `Bearer ${token}`;
    }
    return fetch(API + path, {
      method: "POST",
      headers,
      body: JSON.stringify(batch),
      keepalive: going,
      signal: AbortSignal.timeout(ms),
    });
  }

  /** Calls `notice` with each notice in a stream of Server Sent Events, and
   * `heard` whenever anything comes, a keep-alive too. A notice which is not
   * JSON is left out, and the rest go on. */
  async function readNotices(stream, notice, heard = () => {}) {
    const reader = stream.pipeThrough(new TextDecoderStream()).getReader();
    let text = "";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) {
        return;
      }
      heard();
      text +=value.replaceAll("\r\n", "\n");
      const blocks = text.split("\n\n");
      text = blocks.pop();
      for (const block of blocks) {
        const data = block
          .split("\n")
          .filter((line) => line.startsWith("data:"))
          .map((line) => line.slice(5).trim())
          .join("\n");
        if (data) {
          let parsed;
          try {
            parsed = JSON.parse(data);
          } catch {
            continue;
          }
          notice(parsed);
        }
      }
    }
  }

  /** What a world's stream is kept under: its place, and who it is followed
   * as, a world token's holder or the user signed in, so another account's
   * window never joins the stream of this one's. */
  function followKey(path, token, user, seat) {
    const key = [path, token ?? null, token ? null : (user ?? null)];
    // A world token's holder follows as the seat they chose (see A player's
    // world token in SERVER.md)
    if (token && seat?.character) {
      key.push(seat.character, seat.holder ?? null);
    }
    return JSON.stringify(key);
  }

  /** A model, `shared` if it is the browser's, which windows `connect` to by
   * a port each. `limits.requestMs` is for a test of a request which hangs. */
  function create(shared, limits = {}) {
    const requestMs = limits.requestMs ?? REQUEST_MS;
    const ports = new Set();
    // The signed-in user, { user, session }, or null. The session itself is
    // in a cookie the page cannot read; `session` is this model's own mark
    // of a sign-in or refresh, by which it tells a newer from an older.
    let account = null;
    // Asking the server who is signed in, which the model does once, as its
    // first window says hello.
    let knowing = null;
    // Which build of the page the server last said it has, to tell windows
    // when it is not the one they came with (see Versions in docs/page/module.md).
    let build = null;
    // The browser's other models, an old shared worker beside a new one, as
    // after an upgrade, share the browser's one cookie, and its refresh
    // token, which is used once: the account a model signs in, renews or
    // signs out is told to the others, and one which finds its refresh
    // token spent asks them for the newer.
    const others = typeof BroadcastChannel === "function" ? new BroadcastChannel("charming-account") : null;
    const adoptions = new Set();
    // The refresh under way, which every request finding the session has
    // run out shares.
    let renewing = null;
    let renewals = 0;
    // Whether a request, not the model's own timer, wants the refresh under
    // way, which then signs the account out if it is refused
    let renewAsked = false;
    // Whether the provider has refused to renew, though the session still
    // holds: told to every window, which say so before it runs out
    let ending = false;
    let renewTimer = null;
    // Counts the changes to the world which the model knows of: a notice,
    // or a request which may change it. A read asked for after one is not
    // given the answer to one asked before it.
    let generation = 0;
    // The reads under way, by what was asked, as whom, and when.
    const asking = new Map();
    // The worlds followed, by who sees them: each its one stream.
    const worlds = new Map();
    // Each window's follows, by their id: the world's key.
    const follows = new Map();
    // The signed-in user's own stream, one for every window of the browser
    // (see The local model in PAGE.md): `{ user, stop }`, or null.
    let mine = null;
    // What the GM has chosen and ticked in each world, by its key, which
    // every window of it shows: the windows are linked by it.
    const tables = new Map();
    // What the page measured, waiting to be sent, in the order it came, each
    // `{ item, key, times, from }`: a failure's key, by which the same one
    // again is a time more, and the windows it came from, each with its
    // number, so a window is told when it is taken; and requests sent again,
    // by why.
    const measures = { kept: [], resent: new Map() };
    // This model's own id, by which a server which needs no token counts
    // its batches apart from other pages'
    const sender = newNonce();
    let measuresTimer = null;
    let measuresSent = -Infinity;
    // The last world played with a world's token, for a page with no one
    // signed in to send its measures with.
    let worldToken = null;

    const tell = (port, message) => {
      try {
        port.postMessage(message);
      } catch {
        // A window which has gone hears nothing.
      }
    };

    /** `ended` when nobody signed out: the server refused the sign-in. */
    function setAccount(next, share = true, ended = false) {
      // Another user's reads are not this one's, nor shared with them
      if (account?.user?.id !== next?.user?.id) {
        generation += 1;
        // Another account's window must not go on following as this one
        if (account && next) {
          for (const world of [...worlds.values()]) {
            if (!world.token) {
              for (const port of new Set(world.ports.values())) {
                tell(port, { kind: "shut", key: world.key, message: "This browser is now signed in as someone else." });
              }
              drop(world);
            }
          }
        }
      }
      account = next;
      ending = false;
      for (const port of ports) {
        tell(port, { kind: "account", account, ended });
      }
      renewSoon();
      keepMine();
      if (share) {
        others?.postMessage({ kind: "account", account: next, ended });
      }
    }

    /** Renews the session now and then while someone is signed in and a
     * window is open. One the provider refuses is not signed out for it: the
     * session holds for the rest of its hour, so the windows are told it is
     * running out, and the next request it cannot serve signs out. */
    function renewSoon() {
      clearTimeout(renewTimer);
      renewTimer = null;
      if (!account) {
        return;
      }
      renewTimer = setTimeout(async () => {
        renewTimer = null;
        if (account && ports.size > 0) {
          const spent = account;
          const renewed = await renew(false, true);
          // Not renewed, and not signed out or in as another: the account is
          // as it was, with the refusal said (see `renew`)
          if (!renewed && account === spent) {
            renewSoon();
          }
        } else {
          renewSoon();
        }
      }, limits.renewMs ?? RENEW_EVERY_MS);
    }

    // What another model of the browser says of the account. The cookie is
    // the browser's, so whoever another signed in, renewed or signed out,
    // this one has too; and a newer session asked for is given.
    if (others) {
      others.onmessage = (event) => {
        const said = event.data;
        if (said?.kind === "account" && (said.account?.session ?? null) !== (account?.session ?? null)) {
          setAccount(said.account ?? null, false, said.ended === true);
          for (const done of adoptions) {
            done();
          }
        } else if (said?.kind === "want" && account && said.user === account.user?.id && said.session !== account.session) {
          others.postMessage({ kind: "account", account });
        }
      };
    }

    /** Whether another model of the browser has, by now, a newer session
     * than `spent`'s, which it used first. */
    async function newerThan(spent) {
      const newer = () => account?.user?.id === spent.user?.id && account.session !== spent.session;
      if (!newer() && others) {
        let done;
        const heard = new Promise((resolve) => {
          done = resolve;
          adoptions.add(done);
        });
        others.postMessage({ kind: "want", user: spent.user?.id, session: spent.session });
        await Promise.race([heard, new Promise((resolve) => setTimeout(resolve, OTHERS_MS))]);
        adoptions.delete(done);
      }
      return newer();
    }

    /** Asks the server, once, who the browser's cookie signs in: their
     * session, or else a refresh token alone, which is renewed. Asked again
     * by the next window if the server could not be reached. */
    function known() {
      knowing ??= (async () => {
        try {
          const response = await fetch(`${API}/auth`, { headers: FROM_PAGE, signal: AbortSignal.timeout(requestMs) });
          sawBuild(response);
          const said = await response.json();
          if (account) {
            return;
          }
          if (said?.user) {
            setAccount({ user: said.user, session: newNonce() }, false);
          } else if (said?.can_refresh) {
            await renew(true);
          }
        } catch {
          knowing = null;
        }
      })();
      return knowing;
    }

    /** Notes which build the server says it has, and tells the windows when
     * it changes. */
    function sawBuild(response) {
      const said = response.headers.get("Charming-Build");
      if (said && said !== build) {
        build = said;
        for (const port of ports) {
          tell(port, { kind: "build", build });
        }
      }
    }

    /** Runs a refresh one at a time in the browser, across its models, where
     * it can, so one which waited finds the session another renewed (see
     * `newerThan`) and does not use its token again. */
    function underLock(work) {
      const spent = account;
      const run = async () => {
        // Renewed by another model while this waited its turn, or signed in
        // by one while this one had nobody
        if (account && account !== spent && (!spent || (account.user?.id === spent.user?.id && account.session !== spent.session))) {
          return true;
        }
        return work();
      };
      return typeof navigator !== "undefined" && navigator.locks ? navigator.locks.request("charming-refresh", run) : run();
    }

    /** Gets a new session, by the refresh token in the browser's cookie.
     * False, and signed out, if there can be none. `resuming`, with nobody
     * signed in, as the browser's cookie has a refresh token alone. */
    function renew(resuming = false, quietly = false) {
      if (!account && !resuming) {
        return Promise.resolve(false);
      }
      if (!quietly) {
        renewAsked = true;
      } else if (!renewing) {
        renewAsked = false;
      }
      renewing ??= underLock(async () => {
        renewals += 1;
        const spent = account;
        if (!spent && !resuming) {
          return false;
        }
        const response = await fetch(`${API}/auth/refresh`, {
          method: "POST",
          headers: { "Content-Type": "application/json", ...FROM_PAGE },
          body: "{}",
          signal: AbortSignal.timeout(requestMs),
        });
        sawBuild(response);
        if (response.status === 401) {
          // Used first by another model of the browser, whose session is
          // newer, is not being signed out
          if (spent && (await newerThan(spent))) {
            return true;
          }
          if (account === spent && spent) {
            if (!renewAsked) {
              // Only the timer asked, and the session still holds: said
              // before it runs out, not at the next thing someone does
              ending = true;
              for (const port of ports) {
                tell(port, { kind: "ending" });
              }
              return false;
            }
            setAccount(null, true, true);
          }
          return false;
        }
        // The provider may be down: the account is still good for later.
        if (!response.ok) {
          return false;
        }
        const signed = await response.json();
        // Signed out, or in as another, while it was asked: not put back
        if (account !== spent) {
          return spent ? newerThan(spent) : account !== null;
        }
        setAccount({ user: signed.user, session: newNonce() });
        return true;
      })
        .catch(() => false)
        .finally(() => {
          renewing = null;
        });
      return renewing;
    }

    /** A request, with `token`, or else as the signed-in user, whose session
     * is refreshed if it has run out. Its answer, or what stopped it. One
     * whose answer is lost, e.g. as the network changes, is sent again, with
     * the same nonce if it changes something, so the server gives the first
     * answer rather than doing it twice (see Requests sent again in
     * docs/API.md), but for those under `/auth/`, whose answers it does not keep. `bytes`, e.g. a zip, is sent as it is, in place of a
     * JSON `body`; with `binary`, an answer which is not an error is given
     * as its bytes. */
    async function send(path, { token, method = "GET", body, bytes, binary, character, holder, trace } = {}) {
      const nonce = method === "GET" ? null : newNonce();
      const once = (bearer) => {
        const headers = { ...FROM_PAGE };
        if (nonce) {
          headers["Idempotency-Key"] = nonce;
        }
        if (bearer) {
          headers.Authorization = `Bearer ${bearer}`;
        }
        if (bytes !== undefined) {
          headers["Content-Type"] = bytes.type || "application/zip";
        } else if (body !== undefined) {
          headers["Content-Type"] = "application/json";
        }
        if (character !== undefined) {
          headers["Charming-Character"] = String(character);
        }
        if (holder !== undefined) {
          headers["Charming-Holder"] = String(holder);
        }
        // What the person is doing, which the server's spans are within
        if (trace) {
          headers.traceparent = trace;
        }
        return fetch(API + path, {
          method,
          headers,
          body: bytes ?? (body === undefined ? undefined : JSON.stringify(body)),
          signal: AbortSignal.timeout(bytes !== undefined || binary ? BULK_MS : requestMs),
        });
      };
      const world = token ? path.match(/^\/worlds\/[^/?]+/)?.[0] : null;
      if (world) {
        worldToken = { path: world, token };
      }
      try {
        // A world's token goes in the header, which wins over the cookie;
        // else the browser sends the cookie, if anyone is signed in
        const mark = account?.session;
        // Signing in and refreshing carry no token, so nothing on the server
        // keeps their answers to give again: their code or refresh token is
        // used by the first, though its answer was lost, so they are sent once
        const kept = !path.startsWith("/auth/");
        let response = await (kept ? again(() => once(token)) : once(token));
        // Renewed by another request since this one was sent, or now.
        if (kept && response.status === 401 && !token && account && (account.session !== mark || (await renew()))) {
          resent("session");
          response = await again(() => once(token));
        }
        sawBuild(response);
        const answer =
          binary && response.ok ? await response.arrayBuffer() : await response.json().catch(() => null);
        return { ok: response.ok, status: response.status, answer };
      } catch (e) {
        return { ok: false, status: 0, failed: e.message };
      }
    }

    /** Sends again, after a short wait, a request whose answer never came,
     * as when the network changes under it. An answer, even an error, is
     * what the server said, and is never sent again. */
    async function again(sendIt) {
      for (const wait of RETRY_WAITS_MS) {
        try {
          return await sendIt();
        } catch (e) {
          resent(e?.name === "TimeoutError" ? "timeout" : "network");
          await new Promise((done) => setTimeout(done, wait));
        }
      }
      return sendIt();
    }

    /** How many measures wait to be sent. */
    function measuresWaiting() {
      return measures.kept.length + measures.resent.size;
    }

    /** Sends what was measured once it has waited a while: in a window's
     * own model, when the window is idle, so it holds up nothing a person
     * does. */
    function sendSoon() {
      measuresTimer ??= setTimeout(() => {
        measuresTimer = null;
        const idle = shared ? null : globalThis.requestIdleCallback;
        if (idle) {
          idle(() => sendMeasures(), { timeout: MEASURES_AGAIN_MS });
        } else {
          sendMeasures();
        }
      }, MEASURES_MS);
    }

    /** Keeps something a window measured, to send with the rest: from
     * `port`, as its number `seq`, if the window holds it until it is
     * taken. */
    function measured(item, port = null, seq = null) {
      const from = port && seq != null ? [[port, seq]] : [];
      const key = failureKey(item);
      const again = key ? measures.kept.find((k) => k.key === key) : null;
      if (again) {
        again.times += 1;
        again.from.push(...from);
      } else if (measuresWaiting() < MEASURES_KEPT) {
        measures.kept.push({ item, key, times: 1, from });
      } else {
        return;
      }
      sendSoon();
    }

    /** Counts a request sent again, and why. */
    function resent(why) {
      measures.resent.set(why, (measures.resent.get(why) ?? 0) + 1);
      sendSoon();
    }

    /** A window which sent what it held itself, as it went: what it gave
     * is not sent again. */
    function forget(port) {
      for (const k of [...measures.kept]) {
        const theirs = k.from.filter(([p]) => p === port).length;
        if (theirs === 0) {
          continue;
        }
        k.from = k.from.filter(([p]) => p !== port);
        k.times -= theirs;
        if (k.times <= 0) {
          measures.kept.splice(measures.kept.indexOf(k), 1);
        }
      }
    }

    /** What to send next, of what was measured: failures first, then the
     * rest in the order they came, no more than a batch holds. Each window
     * is told what of its own is taken, so it holds it no longer. */
    function nextBatch() {
      const failures = measures.kept.filter((k) => k.key).slice(0, FAILURES_BATCH);
      const rest = measures.kept.filter((k) => !k.key);
      const resends = [...measures.resent].slice(0, MEASURES_BATCH);
      const taken = [...failures, ...rest].slice(0, MEASURES_BATCH - resends.length);
      if (taken.length === 0 && resends.length === 0) {
        return null;
      }
      for (const k of taken) {
        measures.kept.splice(measures.kept.indexOf(k), 1);
      }
      for (const [why] of resends) {
        measures.resent.delete(why);
      }
      const told = new Map();
      for (const [port, seq] of taken.flatMap((k) => k.from)) {
        told.set(port, [...(told.get(port) ?? []), seq]);
      }
      for (const [port, seqs] of told) {
        tell(port, { kind: "taken", seqs });
      }
      return { ...batchOf(taken, sender), resent: resends.map(([why, times]) => ({ why, times })) };
    }

    /** Sends a batch of what was measured, as whoever is signed in, or with
     * the last world's token, and gives the answer's status, 0 if nothing
     * was sent. A session run out is renewed, and the batch sent again; one
     * which fails otherwise is not sent again: what it measured is lost.
     * With `soon`, it waits if a batch went in the last few seconds; with
     * `going`, it is kept alive, so it arrives though the page goes. */
    async function sendMeasures(soon = false, going = false) {
      clearTimeout(measuresTimer);
      measuresTimer = null;
      if (soon && Date.now() - measuresSent < MEASURES_AGAIN_MS) {
        if (measuresWaiting()) {
          sendSoon();
        }
        return 0;
      }
      const batch = nextBatch();
      if (!batch) {
        return 0;
      }
      measuresSent = Date.now();
      if (measuresWaiting()) {
        sendSoon();
      }
      try {
        const mark = account?.session;
        let response = await postMeasures(batch, account, worldToken, going, requestMs);
        if (response.status === 401 && mark && account && !going && (account.session !== mark || (await renew()))) {
          response = await postMeasures(batch, account, worldToken, going, requestMs);
        }
        return response.status;
      } catch {
        return 0;
      }
    }

    /** A request, sharing a read with any asked for the same, as the same
     * viewer, since the world last changed. */
    function ask(path, options = {}) {
      if ((options.method ?? "GET") !== "GET") {
        generation += 1;
        return send(path, options).finally(() => {
          generation += 1;
        });
      }
      const key = JSON.stringify([
        generation,
        path,
        options.token ?? null,
        options.character ?? null,
        options.holder ?? null,
        options.binary ?? false,
      ]);
      let asked = asking.get(key);
      if (!asked) {
        asked = send(path, options).finally(() => asking.delete(key));
        asking.set(key, asked);
      }
      return asked;
    }

    /** Keeps listening to a world until nobody follows it, from where it got
     * to, telling each window following it. */
    async function listen(world) {
      const { signal } = world.stop;
      const say = (message) => {
        for (const port of world.ports.values()) {
          tell(port, { ...message, key: world.key });
        }
      };
      let wait = RECONNECT_MS;
      while (!signal.aborted) {
        // Cut when nothing has come for a while, as a connection half open
        // says nothing and is never closed
        const idle = new AbortController();
        let timer = null;
        const bump = () => {
          clearTimeout(timer);
          timer = setTimeout(() => idle.abort(), IDLE_MS);
        };
        try {
          // A world's token, or else the cookie of whoever is signed in
          const mark = account?.session;
          const headers = { ...FROM_PAGE };
          if (world.token) {
            headers.Authorization = `Bearer ${world.token}`;
            // Who plays, and as which seat, so its notices are that seat's
            if (world.seat?.character) {
              headers["Charming-Character"] = String(world.seat.character);
            }
            if (world.seat?.holder) {
              headers["Charming-Holder"] = String(world.seat.holder);
            }
          }
          bump();
          const response = await fetch(`${API}${world.path}/events?after=${world.seen}`, {
            headers,
            signal: AbortSignal.any([signal, idle.signal]),
          });
          sawBuild(response);
          if (response.status === 401 && !world.token && account && (account.session !== mark || (await renew()))) {
            // Tried again below, after a wait, so a 401 a new token does not
            // mend is not asked again as fast as the network can
          } else if (response.status === 401 || response.status === 403 || response.status === 404 || response.status === 429) {
            const answer = await response.json().catch(() => null);
            say({ kind: "shut", message: answer?.error ?? "This world can no longer be opened." });
            return drop(world);
          } else if (response.ok) {
            world.live = true;
            say({ kind: "live", live: true });
            await readNotices(response.body, (notice) => {
              // A ping is no change to the world.
              if (!notice.ping) {
                generation += 1;
                world.seen = Math.max(world.seen, notice.last_entry);
                world.kept.push(notice);
                world.kept.splice(0, Math.max(0, world.kept.length - KEPT_NOTICES));
              }
              say({ kind: "notice", notice });
            }, () => {
              // Heard from the server: it is well, so the next wait is the first
              wait = RECONNECT_MS;
              bump();
            });
          }
        } catch {
          // Tried again below, unless nobody follows it now.
        }
        clearTimeout(timer);
        if (signal.aborted) {
          return;
        }
        world.live = false;
        // Half to all of the wait, then the wait doubled
        const delay = wait * (0.5 + Math.random() * 0.5);
        world.retryAt = Date.now() + delay;
        say({ kind: "live", live: false, retry_in: delay });
        resent("stream");
        await new Promise((done) => setTimeout(done, delay));
        wait = Math.min(wait * 2, RECONNECT_MOST_MS);
      }
    }

    /** Listens to the signed-in user's own notices, which say what happens
     * outside any world a window has open, such as a session starting in
     * one of theirs, and tells every window. It stops as `own.stop` is
     * aborted, and waits and tries again as a world's stream does. */
    async function listenMine(own) {
      const { signal } = own.stop;
      let wait = RECONNECT_MS;
      while (!signal.aborted) {
        const idle = new AbortController();
        let timer = null;
        const bump = () => {
          clearTimeout(timer);
          timer = setTimeout(() => idle.abort(), IDLE_MS);
        };
        try {
          const mark = account?.session;
          bump();
          const response = await fetch(`${API}/me/events`, {
            headers: { ...FROM_PAGE },
            signal: AbortSignal.any([signal, idle.signal]),
          });
          sawBuild(response);
          if (response.status === 401) {
            // Tried again below, once a new session is got, if one is
            if (!(account && (account.session !== mark || (await renew())))) {
              return;
            }
          } else if (response.status === 404) {
            // A server with no sign-in has none to tell
            return;
          } else if (response.status === 429) {
            // As many open as this server allows: not asked again at once
            wait = RECONNECT_MOST_MS;
          } else if (response.ok) {
            await readNotices(response.body, (notice) => {
              for (const port of ports) {
                tell(port, { kind: "told", notice });
              }
            }, () => {
              wait = RECONNECT_MS;
              bump();
            });
          }
        } catch {
          // Tried again below, unless it was stopped.
        }
        clearTimeout(timer);
        if (signal.aborted) {
          return;
        }
        await new Promise((done) => setTimeout(done, wait * (0.5 + Math.random() * 0.5)));
        wait = Math.min(wait * 2, RECONNECT_MOST_MS);
      }
    }

    /** Keeps the user's own stream open while someone is signed in and a
     * window is there to be told, and none after, or for another user. */
    function keepMine() {
      const user = ports.size > 0 ? (account?.user?.id ?? null) : null;
      if (mine && mine.user !== user) {
        mine.stop.abort();
        mine = null;
      }
      if (user && !mine) {
        mine = { user, stop: new AbortController() };
        listenMine(mine);
      }
    }

    function drop(world) {
      world.stop.abort();
      worlds.delete(world.key);
      tables.delete(world.key);
      for (const id of world.ports.keys()) {
        follows.delete(id);
      }
    }

    /** Tells every window following a world, but `except`, something about
     * it, once a window. */
    function tellWorld(world, message, except) {
      for (const port of new Set(world.ports.values())) {
        if (port !== except) {
          tell(port, { ...message, key: world.key });
        }
      }
    }

    /** The panels out in windows of their own, which the first window does
     * not show. */
    function outOf(world) {
      return [...new Set([...world.views.values()].flatMap((v) => v.columns.flat()))];
    }

    /** A window follows a world, from the last entry it has read. It is told
     * what the stream has heard since, and what it hears from now on. */
    function follow(port, { id, path, token, after, view, as, seat }) {
      const key = followKey(path, token, as, seat);
      let world = worlds.get(key);
      if (!world) {
        world = {
          key,
          path,
          token,
          seat,
          seen: after,
          kept: [],
          live: false,
          ports: new Map(),
          // What each follow by a window of its own shows: its panels, in
          // columns, and its map.
          views: new Map(),
          stop: new AbortController(),
        };
        worlds.set(key, world);
        listen(world);
      }
      world.ports.set(id, port);
      follows.set(id, key);
      if (view) {
        world.views.set(id, view);
        tellWorld(world, { kind: "out", out: outOf(world) });
      } else {
        tell(port, { kind: "out", key, out: outOf(world) });
      }
      if (tables.has(key)) {
        tell(port, { kind: "table", key, state: tables.get(key) });
      }
      for (const notice of world.kept) {
        if (notice.last_entry > after) {
          tell(port, { kind: "notice", id, notice });
        }
      }
      tell(port, {
        kind: "followed",
        id,
        key,
        live: world.live,
        retry_in: world.live || !world.retryAt ? null : Math.max(0, world.retryAt - Date.now()),
      });
    }

    function unfollow(id) {
      const world = worlds.get(follows.get(id));
      follows.delete(id);
      if (!world) {
        return;
      }
      world.ports.delete(id);
      if (world.views.delete(id)) {
        tellWorld(world, { kind: "out", out: outOf(world) });
      }
      if (world.ports.size === 0) {
        drop(world);
      }
    }

    /** A window chose or ticked something: every other window of the world
     * is told. */
    function share(port, key, state) {
      const world = worlds.get(key);
      if (!world) {
        return;
      }
      tables.set(key, state);
      tellWorld(world, { kind: "table", state }, port);
    }

    /** A window has gone: what it followed is let go. */
    function gone(port) {
      ports.delete(port);
      keepMine();
      for (const world of [...worlds.values()]) {
        for (const [id, p] of [...world.ports]) {
          if (p === port) {
            unfollow(id);
          }
        }
      }
    }

    async function heard(port, message) {
      switch (message.kind) {
        case "hello":
          return tell(port, { kind: "hello", shared, build });
        case "who":
          // Who is signed in, which the model asks the server the first
          // time, as the page cannot read its cookie
          await known();
          return tell(port, { kind: "answer", id: message.id, account });
        case "account":
          return setAccount(message.account);
        case "ask": {
          const answer = await ask(message.path, message.options);
          return tell(port, { kind: "answer", id: message.id, ...answer });
        }
        case "renew":
          return tell(port, { kind: "answer", id: message.id, renewed: await renew() });
        case "follow":
          return follow(port, message);
        case "unfollow":
          return unfollow(message.id);
        case "table":
          return share(port, message.key, message.state);
        case "view": {
          // A window of its own shows another map.
          const world = worlds.get(follows.get(message.id));
          if (world?.views.has(message.id)) {
            world.views.set(message.id, message.view);
          }
          return null;
        }
        case "windows":
          return tell(port, {
            kind: "answer",
            id: message.id,
            windows: [...(worlds.get(message.key)?.views.values() ?? [])],
          });
        case "bye":
          // What was measured goes as the window does: what the window
          // held it sent itself, as a worker may not keep a request alive
          if (message.sentOwn) {
            forget(port);
          }
          sendMeasures(false, true);
          return gone(port);
        case "measured":
          return measured(message.item, port, message.seq);
        case "flush": {
          // A window out of sight sends what was measured, unless it was
          // just sent; a test asks for it now
          const hidden = message.id === undefined;
          const status = await sendMeasures(hidden, hidden);
          return message.id === undefined ? null : tell(port, { kind: "answer", id: message.id, status });
        }
        case "status":
          return tell(port, {
            kind: "answer",
            id: message.id,
            status: {
              shared,
              windows: ports.size,
              streams: worlds.size,
              mine: mine != null,
              following: follows.size,
              out: [...worlds.values()].flatMap(outOf),
              renewals,
            },
          });
        default:
          return null;
      }
    }

    return {
      connect(port) {
        ports.add(port);
        keepMine();
        port.onmessage = (event) => heard(port, event.data);
        if (ending) {
          tell(port, { kind: "ending" });
        }
      },
    };
  }

  /** The window's way to the model: the browser's shared one, or else one of
   * its own. `onAccount` hears each change to the account, from any window,
   * `onEnding` that the provider will not renew the sign-in, and
   * `onTold` each notice of the user's own stream. */
  function open({ onAccount, onBuild = () => {}, onTold = () => {}, onEnding = () => {} }) {
    let next = 0;
    // This window's own, so its follows are told apart from another's.
    const me = crypto.getRandomValues(new Uint32Array(2)).join("-");
    const waiting = new Map();
    const following = new Map();
    let port = null;
    let shared = false;
    // The user signed in, which a follow is keyed by
    let who = null;
    // What this window measured and gave a shared model, by its number,
    // until the model takes it into a batch: a window going sends it itself,
    // as a worker may not keep a request alive once its last window has
    // gone. With the account, or the last world's token, to send it with.
    const held = new Map();
    let heldNext = 0;
    let mine = null;
    let lastWorld = null;

    /** What the model says, by its kind, but for what it tells the follows
     * of a world (see `FOLLOWED`). */
    const HEARD = {
      answer(m) {
        const key = m.id ?? "hello";
        const done = waiting.get(key);
        waiting.delete(key);
        done?.(m);
      },
      hello: (m) => HEARD.answer(m),
      account(m) {
        who = m.account?.user?.id ?? null;
        mine = m.account;
        onAccount(m.account, m.ended === true);
      },
      taken: (m) => m.seqs.forEach((seq) => held.delete(seq)),
      build: (m) => onBuild(m.build),
      ending: () => onEnding(),
      told: (m) => onTold(m.notice),
      followed: (m) => following.get(m.id)?.live(m.live, m.retry_in),
    };

    /** What it says to each of this window's follows of a world, by its kind. */
    const FOLLOWED = {
      notice: (f, m) => f.notice(m.notice),
      live: (f, m) => f.live(m.live, m.retry_in),
      shut: (f, m) => f.shut(m.message),
      table: (f, m) => f.table?.(m.state),
      out: (f, m) => f.out?.(m.out),
    };

    function attach(to) {
      port = to;
      port.onmessage = ({ data: m }) => {
        HEARD[m.kind]?.(m);
        const tell = FOLLOWED[m.kind];
        if (tell) {
          for (const f of following.values()) {
            if (f.key === m.key || f.id === m.id) {
              tell(f, m);
            }
          }
        }
      };
    }

    function own() {
      const channel = new MessageChannel();
      // `charmingModelLimits` is for a page test, which shortens the waits
      create(false, globalThis.charmingModelLimits).connect(channel.port1);
      attach(channel.port2);
      shared = false;
    }

    let wanted = null;
    try {
      wanted = localStorage.getItem(WHERE);
    } catch {
      // Storage refused: the shared model, if there is one.
    }
    if (wanted !== "window" && typeof SharedWorker !== "undefined") {
      try {
        const at = document.querySelector('meta[name="charming-model"]')?.content ?? "model.js";
        const worker = new SharedWorker(scriptUrl(at), { name: "charming" });
        attach(worker.port);
        shared = true;
      } catch {
        own();
      }
    } else {
      own();
    }
    // A window going for good lets go of what it followed; one kept to
    // come back to, as by Back, keeps it.
    addEventListener("pagehide", (event) => {
      if (!event.persisted) {
        let sentOwn = false;
        if (shared && held.size) {
          const kept = new Map();
          for (const item of held.values()) {
            const key = failureKey(item) ?? kept.size;
            const k = kept.get(key);
            if (k) {
              k.times += 1;
            } else {
              kept.set(key, { item, times: 1 });
            }
          }
          held.clear();
          const batch = batchOf([...kept.values()].slice(0, MEASURES_BATCH), newNonce());
          postMeasures(batch, mine, lastWorld, true, CALL_MS).catch(() => {});
          sentOwn = true;
        }
        port.postMessage({ kind: "bye", sentOwn });
      }
    });
    // Out of sight, the page may never be seen again: what it measured goes
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") {
        port.postMessage({ kind: "flush" });
      }
    });

    // A call is given up on when the model does not answer, as one which
    // has died does not.
    const call = (message, ms = CALL_MS) =>
      new Promise((done) => {
        const id = ++next;
        const timer = setTimeout(() => {
          waiting.delete(id);
          done({ ok: false, status: 0, failed: "Charming's model did not answer." });
        }, ms);
        waiting.set(id, (answer) => {
          clearTimeout(timer);
          done(answer);
        });
        port.postMessage({ ...message, id });
      });

    return {
      /** Says hello, and gives the account the model holds, which it asks
       * the server for the first time. A shared model which does not answer
       * is given up for one of the window's own. */
      async hello() {
        const answer = (to) =>
          new Promise((done) => {
            waiting.set("hello", done);
            to.postMessage({ kind: "hello" });
          });
        const late = new Promise((done) => setTimeout(() => done(null), HELLO_MS));
        let said = await Promise.race([answer(port), late]);
        if (!said) {
          waiting.delete("hello");
          own();
          said = await answer(port);
        }
        if (said.build) {
          onBuild(said.build);
        }
        const account = (await call({ kind: "who" })).account ?? null;
        who = account?.user?.id ?? null;
        mine = account;
        return account;
      },
      get shared() {
        return shared;
      },
      ask: (path, options) => {
        const world = options?.token ? path.match(/^\/worlds\/[^/?]+/)?.[0] : null;
        if (world) {
          lastWorld = { path: world, token: options.token };
        }
        return call({ kind: "ask", path, options }, options?.bytes !== undefined || options?.binary ? CALL_BULK_MS : CALL_MS);
      },
      renew: async () => (await call({ kind: "renew" })).renewed,
      setAccount: (account) => {
        who = account?.user?.id ?? null;
        mine = account;
        port.postMessage({ kind: "account", account });
      },
      status: async () => (await call({ kind: "status" })).status,
      /** Gives the model something the page measured, to send with the
       * rest (see `measure.js`). */
      measured: (item) => {
        if (shared) {
          heldNext += 1;
          held.set(heldNext, item);
          // As many as the model keeps: what it could not keep, it never takes
          if (held.size > MEASURES_KEPT) {
            held.delete(held.keys().next().value);
          }
          port.postMessage({ kind: "measured", item, seq: heldNext });
        } else {
          port.postMessage({ kind: "measured", item });
        }
      },
      /** Sends what the model has measured now, and gives the status the
       * server answered, 0 if nothing was sent. */
      sendMeasures: async () => (await call({ kind: "flush" })).status,
      /** Follows a world's notices, as `token`'s holder or the signed-in
       * user, from entry `after`, in a window showing `view` alone, its
       * columns of panels and its map, or in the first, with null. Hears
       * what is chosen and ticked in any window of it, and which panels are
       * out in windows of their own. Gives a way to stop, a way to share what
       * this window chose and ticked, and a way to say it shows another map. */
      follow(path, token, after, { notice, live, shut, table, out }, view = null, seat = null) {
        const id = `${me}:${++next}`;
        let key = followKey(path, token, who, seat);
        following.set(id, { id, key, notice, live, shut, table, out });
        port.postMessage({ kind: "follow", id, path, token, after, view, as: who, seat });
        return {
          /** A world token's holder chose the seat they play: followed again
           * as it, from entry `from`. */
          seat(character, from) {
            const now = { character, holder: seat?.holder };
            port.postMessage({ kind: "unfollow", id });
            key = followKey(path, token, who, now);
            following.get(id).key = key;
            port.postMessage({ kind: "follow", id, path, token, after: from, view, as: who, seat: now });
          },
          shows(next) {
            port.postMessage({ kind: "view", id, view: next });
          },
          /** The world's windows of their own, each as it says it shows. */
          windows: async () => (await call({ kind: "windows", key })).windows ?? [],
          stop() {
            following.delete(id);
            port.postMessage({ kind: "unfollow", id });
          },
          share(state) {
            port.postMessage({ kind: "table", key, state });
          },
        };
      },
    };
  }

  return { create, open, readNotices, newNonce, followKey, scriptUrl };
})();

// In a SharedWorker, the model is the worker's, and each window which opens
// it connects to it.
if (typeof SharedWorkerGlobalScope !== "undefined" && self instanceof SharedWorkerGlobalScope) {
  const model = Model.create(true);
  self.onconnect = (event) => model.connect(event.ports[0]);
}
