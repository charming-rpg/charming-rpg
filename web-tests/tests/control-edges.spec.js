// A control's edge is seen: fields and plain buttons have a border at least
// 3 to 1 against what is behind them (WCAG 1.4.11), in light and dark, on
// the first screen, in the workshop and in a world (see Colour in PAGE.md).
const { expect, test } = require("@playwright/test");
const { api, enter, firstScreen, signedIn, table } = require("./helpers");

/** The visible, usable controls on the page whose border is under 3 to 1
 * against what is behind them, each as a line saying which. */
const weak = (page) =>
  page.evaluate(() => {
    const parse = (c) => {
      const m = c.match(/rgba?\(([^)]+)\)/);
      const p = m ? m[1].split(/[ ,/]+/).filter(Boolean).map(Number) : [0, 0, 0, 0];
      return { r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 };
    };
    const over = (top, under) => ({
      r: top.r * top.a + under.r * (1 - top.a),
      g: top.g * top.a + under.g * (1 - top.a),
      b: top.b * top.a + under.b * (1 - top.a),
      a: 1,
    });
    const lum = ({ r, g, b }) => {
      const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
      return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
    };
    const ratio = (x, y) => {
      const [a, b] = [lum(x), lum(y)].sort((p, q) => q - p);
      return (a + 0.05) / (b + 0.05);
    };
    const behind = (node) => {
      const layers = [];
      for (let n = node.parentElement; n; n = n.parentElement) {
        layers.push(parse(getComputedStyle(n).backgroundColor));
      }
      return layers.reverse().reduce((under, top) => over(top, under), { r: 255, g: 255, b: 255, a: 1 });
    };
    const found = [];
    const controls = document.querySelectorAll("button, input, select, textarea");
    for (const node of controls) {
      if (node.disabled || node.getAttribute("aria-disabled") === "true") continue;
      if (node.matches("input[type=checkbox], input[type=radio], input[type=hidden], input[type=file]")) continue;
      const box = node.getBoundingClientRect();
      if (box.width < 4 || box.height < 4) continue;
      const s = getComputedStyle(node);
      if (s.visibility === "hidden" || s.borderTopStyle !== "solid" || parseFloat(s.borderTopWidth) < 1) continue;
      const edge = parse(s.borderTopColor);
      if (edge.a === 0) continue;
      const outside = behind(node);
      const inside = over(parse(s.backgroundColor), outside);
      // The edge is seen against what is behind and what is within; a filled
      // control may instead be told by its fill alone
      const least = Math.min(ratio(over(edge, outside), outside), ratio(over(edge, outside), inside));
      const filled = ratio(inside, outside);
      if (least < 3 && filled < 3) {
        const name = node.textContent.trim().slice(0, 20) || node.getAttribute("aria-label") || node.name || "";
        found.push(`${node.tagName.toLowerCase()}.${[...node.classList].join(".")} "${name}" ${least.toFixed(2)}`);
      }
    }
    return found;
  });

test.describe("a control's edge", () => {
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

  // Every screen is measured before any is judged, so a run says all
  const found = [];
  const bothThemes = async (what) => {
    for (const scheme of ["light", "dark"]) {
      await gm.page.emulateMedia({ colorScheme: scheme });
      for (const line of await weak(gm.page)) {
        found.push(`${what} in ${scheme}: ${line}`);
      }
    }
    await gm.page.emulateMedia({ colorScheme: "light" });
  };

  test("is 3 to 1 on the first screen, in the workshop and in a world, light and dark", async () => {
    const page = gm.page;
    await firstScreen(gm);
    await bothThemes("the first screen");
    const workshop = page.locator(".workshop-panel");
    await workshop.getByRole("button", { name: "New design", exact: true }).click();
    await expect(workshop.getByLabel("Name").first()).toBeVisible();
    await bothThemes("the workshop's new design form");
    const name = `Edges ${Date.now().toString(36)}`;
    await workshop.getByLabel("Name").first().fill(name);
    await workshop.getByLabel("Game system").first().selectOption({ label: "Uugh!" });
    await workshop.getByLabel("Start from").selectOption({ label: "A copy of Morning Bonk" });
    await workshop.getByLabel("Show me everything").check();
    await workshop.getByRole("button", { name: "Make it" }).click();
    await expect(page.getByRole("heading", { name: `Workshop · ${name}` })).toBeVisible();
    for (const tab of ["Editor", "Party", "Graph"]) {
      await page.locator(".ws-tabs").getByRole("button", { name: tab, exact: true }).click();
      await bothThemes(`the workshop's ${tab}`);
    }
    const made = (await api(gm, "GET", "/designs")).body.designs.find((d) => d.name === name);
    for (const w of (await api(gm, "GET", `/designs/${made.id}`)).body.worlds) {
      await api(gm, "DELETE", `/worlds/${w.world}`);
    }
    await api(gm, "DELETE", `/designs/${made.id}`);
    const id = await table(gm, "duel_night", []);
    await enter(gm, id);
    await expect(page.locator(".gm-tabs")).toBeVisible();
    await bothThemes("a world's screen");
    expect([...new Set(found)]).toEqual([]);
  });
});
