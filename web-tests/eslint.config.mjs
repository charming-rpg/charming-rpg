// ESLint's rules for the page's scripts, the page's tests and the
// play-testers' helpers: mistakes only, not a style, such as a name never
// defined, a variable never used, code which cannot be reached or a key said
// twice. Run by scripts/check-js.sh, before every commit.
import globals from "globals";

const mistakes = {
  "constructor-super": "error",
  "for-direction": "error",
  "getter-return": "error",
  "no-async-promise-executor": "error",
  "no-class-assign": "error",
  "no-compare-neg-zero": "error",
  "no-cond-assign": "error",
  "no-const-assign": "error",
  "no-constant-binary-expression": "error",
  "no-constant-condition": ["error", { checkLoops: false }],
  "no-debugger": "error",
  "no-delete-var": "error",
  "no-dupe-args": "error",
  "no-dupe-class-members": "error",
  "no-dupe-else-if": "error",
  "no-dupe-keys": "error",
  "no-duplicate-case": "error",
  "no-empty-character-class": "error",
  "no-empty-pattern": "error",
  "no-ex-assign": "error",
  "no-fallthrough": "error",
  "no-func-assign": "error",
  "no-global-assign": "error",
  "no-import-assign": "error",
  "no-invalid-regexp": "error",
  "no-irregular-whitespace": "error",
  "no-loss-of-precision": "error",
  "no-misleading-character-class": "error",
  "no-new-native-nonconstructor": "error",
  "no-obj-calls": "error",
  "no-redeclare": "error",
  "no-self-assign": "error",
  "no-self-compare": "error",
  "no-setter-return": "error",
  "no-shadow-restricted-names": "error",
  "no-sparse-arrays": "error",
  "no-this-before-super": "error",
  "no-undef": "error",
  "no-unexpected-multiline": "error",
  "no-unreachable": "error",
  "no-unsafe-finally": "error",
  "no-unsafe-negation": "error",
  "no-unsafe-optional-chaining": "error",
  // An expression whose value is thrown away, as `a && b()` or `a ? b() : c()`
  // said as a statement, which reads as a test whose result was forgotten
  "no-unused-expressions": "error",
  "no-unused-labels": "error",
  "no-unused-private-class-members": "error",
  "no-unused-vars": ["error", { ignoreRestSiblings: true }],
  "no-useless-backreference": "error",
  "require-yield": "error",
  "use-isnan": "error",
  "valid-typeof": "error",
};

const CLASSIC = ["crates/charming-rpg-server/web/model.js", "crates/charming-rpg-server/web/previews.js"];

export default [
  // Others' code, as it was published; and signin.js, the body of an async
  // function which pw.mjs runs, with its `return`, which is not a script
  {
    ignores: ["crates/charming-rpg-server/web/vendor/**", "scripts/playtest/signin.js"],
  },
  {
    linterOptions: { reportUnusedDisableDirectives: "error" },
    rules: mistakes,
  },
  // The page's own scripts, each a module
  {
    files: ["crates/charming-rpg-server/web/**/*.js"],
    ignores: CLASSIC,
    languageOptions: {
      sourceType: "module",
      globals: { ...globals.browser, Model: "readonly" },
    },
  },
  // But the model, which is also a SharedWorker's script, and the worker
  // which works out a step's previews: classic scripts (see CLASSIC in
  // crates/charming-rpg-server/src/web.rs)
  {
    files: CLASSIC,
    languageOptions: {
      sourceType: "script",
      globals: { ...globals.browser, ...globals.worker, ...globals.sharedworker, SharedWorkerGlobalScope: "readonly" },
    },
  },
  // The page's tests, in Node, with CommonJS, and what they run in the
  // page, by `page.evaluate`, in the browser, where the page's own
  // `charming` and `Model` are
  {
    files: ["web-tests/**/*.js"],
    languageOptions: {
      sourceType: "commonjs",
      globals: { ...globals.node, ...globals.browser, charming: "readonly", Model: "readonly" },
    },
    rules: {
      // A request caught by page.route goes on by passOn in helpers.js, which
      // sends it again if its connection is found closed: route.fetch alone
      // fails then, "socket hang up", as page.request.get does without `getAs`
      "no-restricted-syntax": [
        "error",
        {
          selector: "CallExpression[callee.type='MemberExpression'][callee.property.name='fetch']",
          message: 'A route caught by page.route goes on by passOn(route) from helpers.js, which sends it again on "socket hang up".',
        },
        {
          selector: "CallExpression[callee.object.property.name='request'][callee.property.name=/^(get|head|post|put|patch|delete)$/]",
          message: 'A request sent without the page goes by getAs(page, address) from helpers.js, which sends it again on "socket hang up".',
        },
      ],
    },
  },
  // The play-testers' helpers, in Node, and what they run in the page
  {
    files: ["scripts/playtest/**/*.mjs"],
    languageOptions: { sourceType: "module", globals: { ...globals.node, ...globals.browser } },
  },
];
