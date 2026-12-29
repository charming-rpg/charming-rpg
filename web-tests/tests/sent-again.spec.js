const http = require("node:http");
const { expect, test } = require("@playwright/test");
const { getAs, passOn } = require("./helpers");

// A request the tests send themselves, not the browser, is sent again if its
// connection is lost (see sentAgain in helpers.js). Three lost in a row failed
// a run on 2026-12-29, so that many are met here: by a server which closes
// each connection without an answer, until it has closed three.
test.describe("a request lost three times in a row", () => {
  let server, asked, address;

  test.beforeEach(async () => {
    asked = 0;
    server = http.createServer((request, response) => {
      asked += 1;
      if (asked <= 3) {
        request.socket.destroy();
      } else {
        response.end("here at last");
      }
    });
    await new Promise((done) => server.listen(0, "127.0.0.1", done));
    address = `http://127.0.0.1:${server.address().port}/`;
  });

  test.afterEach(() => new Promise((done) => {
    server.close(done);
    server.closeAllConnections();
  }));

  test("is answered in the end, by getAs", async ({ page }) => {
    expect(await (await getAs(page, address)).text()).toBe("here at last");
    expect(asked).toBe(4);
  });

  test("is answered in the end, by passOn", async ({ page }) => {
    await page.route(address, async (route) => route.fulfill({ response: await passOn(route) }));
    await page.goto(address);
    await expect(page.locator("body")).toHaveText("here at last");
    expect(asked).toBe(4);
  });
});
