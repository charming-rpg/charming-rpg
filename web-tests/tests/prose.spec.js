// Prose on the page (see Prose on the page in PAGE.md), tested by itself:
// the reader held to the cases the language's reader is held to, and the
// drawing of a list, a table and a fold, mounted on the first screen, where
// every script of the page is loaded.
const fs = require("fs");
const path = require("path");
const { expect, test } = require("@playwright/test");

const CASES = JSON.parse(
  fs.readFileSync(path.join(__dirname, "../../crates/charming-rpg-dsl/tests/prose_cases.json"), "utf8"),
);

const LONG = [
  "**Darkvision.** You have Darkvision with a range of 60 feet.",
  "You gain these benefits:\n- **Speed.** Your Speed increases by 10 feet.\n- You can *Dash* as a Bonus Action.",
  "| Spell | Charge Cost |\n|---|--:|\n| Cure Wounds | 1 charge per spell level |\n| **Lesser Restoration** | 2 |",
].join("\n\n");

/** Draws `text` as prose in a box of `width` pixels on the first screen;
 * `fold` is true or false, or the props to draw it with, e.g. `{ brief:
 * true }`. */
async function mount(page, text, fold, width = 600) {
  await page.evaluate(
    async ({ text, fold, width }) => {
      const { Prose } = await import("./prose.js");
      const { h, render } = await import("./vdom.js");
      document.querySelector("#prose-test")?.remove();
      const host = document.createElement("main");
      host.id = "prose-test";
      host.style.width = `${width}px`;
      document.body.prepend(host);
      render(h(Prose, typeof fold === "object" ? { text, ...fold } : { text, fold }), host);
    },
    { text, fold, width },
  );
  return page.locator("#prose-test");
}

test.describe("prose", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.waitForFunction(() => typeof charming === "object");
  });

  test("the reader reads every case of the language's reader alike", async ({ page }) => {
    const failures = await page.evaluate(async (cases) => {
      const { escapeProse, plainProse, readProse } = await import("./prose.js");
      const failed = [];
      for (const c of cases.read) {
        if (JSON.stringify(readProse(c.text)) !== JSON.stringify(c.blocks)) {
          failed.push(`${c.name}: blocks ${JSON.stringify(readProse(c.text))}`);
        }
        if (plainProse(c.text) !== c.plain) {
          failed.push(`${c.name}: plain ${JSON.stringify(plainProse(c.text))}`);
        }
      }
      for (const c of cases.escape) {
        if (escapeProse(c.value) !== c.prose) {
          failed.push(`${c.name}: escape ${JSON.stringify(escapeProse(c.value))}`);
        }
      }
      return failed;
    }, CASES);
    expect(failures).toEqual([]);
    expect(CASES.read.length).toBeGreaterThan(15);
  });

  test("draws paragraphs, strong, a list and a table, each as its element", async ({ page }) => {
    const box = await mount(page, LONG, false);
    await expect(box.locator("p").first()).toHaveText("Darkvision. You have Darkvision with a range of 60 feet.");
    await expect(box.locator("p strong").first()).toHaveText("Darkvision.");
    await expect(box.locator("ul > li")).toHaveCount(2);
    await expect(box.locator("li em")).toHaveText("Dash");
    await expect(box.locator("table th")).toHaveText(["Spell", "Charge Cost"]);
    await expect(box.locator("table tbody tr")).toHaveCount(2);
    await expect(box.locator("td").last()).toHaveCSS("text-align", "right");
    // Not folded without `fold`
    await expect(box.getByRole("button", { name: "More" })).toHaveCount(0);
  });

  test("folds long prose to its first paragraph, More opens it and Less shuts it", async ({ page }) => {
    const box = await mount(page, LONG, true);
    const more = box.getByRole("button", { name: "More" });
    await expect(more).toHaveAttribute("aria-expanded", "false");
    await expect(box.locator("p")).toHaveCount(1);
    await expect(box.locator("table")).toHaveCount(0);
    // Reached and pressed by keyboard
    await more.focus();
    await page.keyboard.press("Enter");
    const less = box.getByRole("button", { name: "Less" });
    await expect(less).toHaveAttribute("aria-expanded", "true");
    await expect(box.locator("table")).toHaveCount(1);
    await expect(box.locator("ul")).toHaveCount(1);
    await less.click();
    await expect(box.getByRole("button", { name: "More" })).toHaveAttribute("aria-expanded", "false");
    await expect(box.locator("table")).toHaveCount(0);
  });

  test("short prose is not folded, even where folding is asked for", async ({ page }) => {
    const box = await mount(page, "You have Darkvision.", true);
    await expect(box.locator("p")).toHaveCount(1);
    await expect(box.getByRole("button")).toHaveCount(0);
  });

  test("brief prose shows its first paragraph and no button, for a card which holds none", async ({ page }) => {
    // An option's card, which is the button choosing it (see Prose in docs/page/module.md)
    const box = await mount(page, LONG, { brief: true });
    await expect(box.locator("p")).toHaveCount(1);
    await expect(box.locator("table")).toHaveCount(0);
    await expect(box.getByRole("button")).toHaveCount(0);
    // Short, it is whole
    const short = await mount(page, "You have Darkvision.", { brief: true });
    await expect(short.locator("p")).toHaveText("You have Darkvision.");
  });

  test("one long paragraph is cut, and opens as well", async ({ page }) => {
    const box = await mount(page, "The sand shivers and the walls hum. ".repeat(40), true, 300);
    await expect(box.getByRole("button", { name: "More" })).toBeVisible();
    const cut = (await box.locator(".prose-body").boundingBox()).height;
    await box.getByRole("button", { name: "More" }).click();
    const open = (await box.locator(".prose-body").boundingBox()).height;
    expect(open).toBeGreaterThan(cut * 2);
  });

  test("a wide table scrolls inside its box, never the page", async ({ page }) => {
    const wide = `| ${Array.from({ length: 12 }, (_, i) => `Column number ${i}`).join(" | ")} |\n|${"---|".repeat(12)}\n| ${Array.from({ length: 12 }, (_, i) => `cell ${i}`).join(" | ")} |`;
    const box = await mount(page, wide, false, 320);
    const scrolls = await box.locator(".prose-table").evaluate((t) => t.scrollWidth > t.clientWidth);
    expect(scrolls).toBe(true);
    const page_ = await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);
    expect(page_).toBe(true);
  });

  test("script and HTML in prose are drawn as text", async ({ page }) => {
    const text = "<script>window.hacked = 1</script> and <b>bold</b> and **strong**\n\n<img src=x onerror=\"window.hacked = 2\">";
    const box = await mount(page, text, false);
    await expect(box.locator("script, b, img")).toHaveCount(0);
    await expect(box).toContainText("<script>window.hacked = 1</script> and <b>bold</b> and");
    await expect(box.locator("strong")).toHaveText("strong");
    expect(await page.evaluate(() => window.hacked)).toBeUndefined();
  });

  test("a tooltip reads prose plain", async ({ page }) => {
    const plain = await page.evaluate(async (text) => (await import("./prose.js")).plainProse(text), LONG);
    expect(plain).toContain("Darkvision. You have Darkvision");
    expect(plain).toContain("- Speed. Your Speed increases by 10 feet.");
    expect(plain).toContain("Cure Wounds | 1 charge per spell level");
    expect(plain).not.toContain("**");
  });
});
