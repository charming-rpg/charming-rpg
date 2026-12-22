const { expect, test } = require("@playwright/test");

// An encounter's creatures are counted by kind (see Turns in PAGE.md): the
// page's own function, imported in the page as its modules import it.
const inWords = (page, cases) =>
  page.evaluate(async (cases) => {
    const { creaturesInWords } = await import("./fights.js");
    return cases.map(creaturesInWords);
  }, cases);

test("creatures named apart by a number are counted with their kind", async ({ page }) => {
  await page.goto("/");
  const goblin = (label, count, entity) => ({ label, count, ...(entity ? { entity } : {}) });
  const said = await inWords(page, [
    // Three made and one of the scenario's own, "Goblin warrior 2": four
    [goblin("Goblin warrior", 3), goblin("Goblin warrior 2", 1, 7)],
    // Two of the scenario's own, with the kind not there
    [goblin("Guard 1", 1, 4), goblin("Guard 2", 1, 5)],
    // A lone name ending in a number, or another kind, is left as it is
    [goblin("Room 101", 1, 9), goblin("Troll", 1)],
    // Groups of one kind are counted together
    [goblin("Goblin", 2), goblin("Troll", 1), goblin("Goblin", 2)],
  ]);
  expect(said).toEqual(["4 × Goblin warrior", "2 × Guard", "Room 101, Troll", "4 × Goblin, Troll"]);
});
