// The workshop's polish: its blocks in the dark, and its tab row at 390
// pixels wide (see The workshop in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, firstScreen, signedIn } = require("./helpers");

test.describe("the workshop, polished", () => {
  let gm;

  test.beforeAll(async ({ browser }) => {
    gm = await signedIn(browser, "gm");
  });

  test.afterEach(() => {
    expect(gm.problems).toEqual([]);
  });

  test.afterAll(async () => {
    await gm.context.close();
  });

  const design = async () => {
    await firstScreen(gm);
    const page = gm.page;
    const name = `Polish ${Date.now().toString(36)}`;
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    return name;
  };

  const removed = async (name) => {
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      expect((await api(gm, "DELETE", `/worlds/${w.world}`)).status).toBe(200);
    }
    expect((await api(gm, "DELETE", `/designs/${made.id}`)).status).toBe(200);
  };

  /** Contrast of two rgb() strings, as WCAG says. */
  const contrast = (a, b) => {
    const lum = (css) => {
      const [r, g, b2] = css.match(/[\d.]+/g).slice(0, 3).map((v) => {
        const c = Number(v) / 255;
        return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
      });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b2;
    };
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };

  test("blocks have their own colours in the dark, with text readable on each", async () => {
    const name = await design();
    const page = gm.page;
    await page.getByRole("button", { name: "Open scenario.charmrpg" }).click();
    await page.getByLabel("View").selectOption("blocks");
    await expect(page.locator(".blk.k-rule").first()).toBeVisible();
    const colours = () =>
      page.locator(".blk[class*='k-']").evaluateAll((blocks) => {
        const seen = {};
        for (const b of blocks) {
          const kind = [...b.classList].find((c) => c.startsWith("k-"));
          const s = getComputedStyle(b);
          seen[kind] = { back: s.backgroundColor, ink: s.color };
        }
        return seen;
      });
    await page.emulateMedia({ colorScheme: "light" });
    const light = await colours();
    await page.emulateMedia({ colorScheme: "dark" });
    const dark = await colours();
    const kinds = Object.keys(dark);
    expect(kinds.length).toBeGreaterThan(2);
    for (const kind of kinds) {
      expect(dark[kind].back, kind).not.toBe(light[kind].back);
      expect(contrast(dark[kind].back, dark[kind].ink), kind).toBeGreaterThanOrEqual(4.5);
    }
    // Still told apart: no two kinds the same colour
    expect(new Set(kinds.map((k) => dark[k].back)).size).toBe(kinds.length);
    await page.emulateMedia({ colorScheme: "light" });
    for (const kind of Object.keys(light)) {
      expect(contrast(light[kind].back, light[kind].ink), kind).toBeGreaterThanOrEqual(4.5);
    }
    await removed(name);
  });

  /** A colour's place in OKLab, from an rgb() string. */
  const oklab = (css) => {
    const [r, g, b] = css.match(/[\d.]+/g).slice(0, 3).map((v) => {
      const c = Number(v) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    const [l, m, s] = [0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b, 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b, 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b].map(Math.cbrt);
    return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
  };

  test("no two kinds of block, or of graph node, are as close as roll-modifier and roll-tag were", async () => {
    // Palette B, chosen by the user on 2026-12-15: every kind's colour in the
    // light and the dark, at least 1 apart in OKLab (times 100); the pair
    // above were 0.6 and 0.4 apart
    const kinds = ["rule", "attribute", "status", "event", "action", "command", "function", "procedure", "encounter", "definition", "watcher", "reaction", "ask", "roll-modifier", "roll-tag", "outcome", "derived", "map", "sheet", "system", "creature"];
    const graph = ["attribute", "derived", "event", "action", "command", "ask", "rule", "watcher", "reaction", "procedure", "function", "definition", "status", "roll-modifier", "roll-tag", "outcome", "encounter"];
    // and the eight an entity's block wears by its sort, 3 or more from every other
    const looks = [0, 1, 2, 3, 4, 5, 6, 7];
    const page = gm.page;
    await page.goto("/");
    const read = (names) =>
      page.evaluate((list) => {
        const probe = document.body.appendChild(document.createElement("i"));
        const out = {};
        for (const n of list) {
          probe.style.color = `var(--${n})`;
          out[n] = getComputedStyle(probe).color;
        }
        probe.remove();
        return out;
      }, names);
    for (const scheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme: scheme });
      const sets = [
        [[...kinds.map((k) => `kind-${k}-strong`), ...looks.map((i) => `look-${i}-strong`)], `${scheme} strong`],
        ...(scheme === "light" ? [[graph.map((k) => `kind-${k}`), "graph"]] : []),
      ];
      for (const [names, what] of sets) {
        const colours = await read(names);
        for (let i = 0; i < names.length; i++) {
          for (let j = i + 1; j < names.length; j++) {
            const [a, b] = [oklab(colours[names[i]]), oklab(colours[names[j]])];
            const apart = Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) * 100;
            const least = names[i].startsWith("look-") || names[j].startsWith("look-") ? 3 : 1;
            expect(apart, `${what}: ${names[i]} and ${names[j]}`).toBeGreaterThanOrEqual(least);
          }
        }
        if (what.endsWith("strong")) {
          for (const n of names) {
            expect(contrast("rgb(255, 255, 255)", colours[n]), `${what}: ${n}`).toBeGreaterThanOrEqual(4.5);
          }
        }
        if (what === "graph") {
          for (const n of names) {
            expect(contrast(colours[n], "rgb(34, 34, 34)"), n).toBeGreaterThanOrEqual(7);
          }
        }
      }
    }
    // A prose box (a map's description) reads in the light and the dark: its
    // words in the page's ink on its paper
    for (const scheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme: scheme });
      const box = await page.evaluate(() => {
        const wrap = document.body.appendChild(document.createElement("div"));
        wrap.className = "workshop";
        const sock = wrap.appendChild(document.createElement("span"));
        sock.className = "sock s-prose";
        const area = sock.appendChild(document.createElement("textarea"));
        area.className = "blk-socket blk-prose";
        area.value = "Squat green stone";
        const s = getComputedStyle(area);
        const out = { ink: s.color, back: s.backgroundColor };
        wrap.remove();
        return out;
      });
      expect(contrast(box.ink, box.back), `prose box, ${scheme}`).toBeGreaterThanOrEqual(7);
    }
    await page.emulateMedia({ colorScheme: "light" });
  });

  test("at 390 pixels wide the workshop does not scroll sideways and every tab can be reached", async () => {
    const name = await design();
    const page = gm.page;
    await page.setViewportSize({ width: 390, height: 800 });
    const wide = () => page.evaluate(() => document.documentElement.scrollWidth);
    expect(await wide()).toBeLessThanOrEqual(390);
    const tabs = page.locator(".ws-tabs");
    const party = tabs.getByRole("button", { name: "Party", exact: true });
    await party.scrollIntoViewIfNeeded();
    const box = await party.boundingBox();
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
    await party.click();
    await expect(party).toHaveAttribute("aria-pressed", "true");
    expect(await wide()).toBeLessThanOrEqual(390);
    await page.getByRole("button", { name: "Editor", exact: true }).click();
    expect(await wide()).toBeLessThanOrEqual(390);
    await page.setViewportSize({ width: 1280, height: 800 });
    await removed(name);
  });
});
