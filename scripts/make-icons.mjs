// Makes Charming's PNG icons from crates/charming-rpg-server/web/icon/icon.svg,
// with the Chromium Playwright installs for the page's tests, and copies the
// icon to Dex's theme. Run `npm ci` in web-tests/ first:
//   node scripts/make-icons.mjs
import { createRequire } from "node:module";
import { readFileSync, writeFileSync, copyFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { chromium } = createRequire(join(root, "web-tests", "package.json"))("playwright");
const dir = join(root, "crates/charming-rpg-server/web/icon");
const svg = readFileSync(join(dir, "icon.svg"), "utf8");
const theme = join(root, "deploy/dex/theme");

const browser = await chromium.launch();
for (const [size, name] of [[32, "icon-32.png"], [180, "icon-180.png"]]) {
  const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 });
  await page.setContent(`<style>html,body{margin:0;background:${size < 180 ? "transparent" : "#2c4a58"}}svg{display:block;width:${size}px;height:${size}px}</style>${svg}`);
  // The home screen fills the corners itself, black if left clear
  const png = await page.screenshot({ omitBackground: size < 180, clip: { x: 0, y: 0, width: size, height: size } });
  writeFileSync(join(dir, name), png);
  await page.close();
}
await browser.close();
copyFileSync(join(dir, "icon.svg"), join(theme, "icon.svg"));
copyFileSync(join(dir, "icon-32.png"), join(theme, "favicon.png"));
