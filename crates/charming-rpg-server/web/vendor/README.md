# Others' code the page carries

Each file is as it was published, unchanged, so it can be checked against its source. The page imports it by its plain name, which the import map the server writes gives its stamp (`VENDOR` in `crates/charming-rpg-server/src/web.rs`).

| File | What it is | From | Licence |
|---|---|---|---|
| `preact.js` | Preact 11.2.0, `dist/preact.mjs` | `https://registry.npmjs.org/preact/-/preact-11.2.0.tgz`, sha512 `/HfHI/7N84e6GrWBJ3J280z3mLaRJiDcSvj/A+y/4AbLnND/1UlGHe1sR6oYuTGwId0nP7dqDU9OnLxMPZ7xBg==` | MIT, `LICENSE-preact` |

It has no `eval` and makes no function from text, so the page's security policy holds. It sets `innerHTML` only for `dangerouslySetInnerHTML`, which the page's own scripts are held never to use (`the_web_page_knows_no_game_and_shows_text_as_text` in `crates/charming-rpg-server/tests/api/page.rs`). Its last line names a source map, which is not served: a browser asks for it only while its developer tools are open.
