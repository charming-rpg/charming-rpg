// Signs a play-tester's browser in through Dex by email, its password read
// from deploy/dex/credentials.generated inside the browser's run, never
// printed. __WHO__ is the email, put in by sed, from the top of the
// repository:
//
//   sed 's/__WHO__/gm@example.org/' scripts/playtest/signin.js | node scripts/playtest/pw.mjs gm run
//
// It signs in at PLAYTEST_URL, or else the local stack behind Envoy.
const fs = await import("fs");
const email = "__WHO__";
const line = fs.readFileSync(`${process.cwd()}/deploy/dex/credentials.generated`, "utf8")
  .split("\n").find((l) => l.startsWith(email + ":"));
if (!line) throw new Error(`${email} is not in deploy/dex/credentials.generated`);
const password = line.slice(email.length + 1).trim();
const url = process.env.PLAYTEST_URL ?? "https://localhost:7878/";
await page.goto(url, { waitUntil: "domcontentloaded" });
await page.getByRole("button", { name: "Sign in with Email" }).click();
await page.waitForSelector("input[name=login]", { timeout: 15000 });
await page.fill("input[name=login]", email);
await page.fill("input[name=password]", password);
await page.click("button[type=submit]");
await page.waitForURL((u) => !u.pathname.includes("/dex"), { timeout: 20000 });
await page.waitForTimeout(1500);
return "signed in as " + email + " at " + page.url();
