/**
 * @file eslint.config.js
 * @brief Self-contained ESLint flat configuration of the `eastronsdmmonitor` JavaScript sources (DES-125).
 * @details Exports one configuration array for ESLint 9 or later without any npm dependency. The
 *          repository declares no Node package manifest, so the recommended rule set of `@eslint/js`
 *          10.0.1 is inlined as literal rule identifiers instead of being imported, and the browser
 *          globals of the embedded status application (`window`, `document`, `fetch`, `setInterval`)
 *          are declared explicitly because that script is served as a classic browser script
 *          (REQ-069); the CommonJS test under `tests` declares its Node globals the same way. The JavaScript files of the `src` tree and of `tests` receive rules; every other
 *          path is left untouched. The static verification phase (`cli-usereq static-check`, DES-039) executes
 *          ESLint over `src` and `tests` with this configuration. Complexity: O(1).
 * @satisfies DES-125
 */

/**
 * @brief Browser globals referenced by `src/eastronsdmmonitor/service/web/app.js`.
 * @details Every global is `readonly`: the status application never assigns them. Every other
 *          free identifier of the script (for example `Date`, `Math`, `JSON`, `Error`) is an
 *          ECMAScript built-in that `no-undef` resolves through `ecmaVersion`.
 */
const BROWSER_GLOBALS = Object.freeze({
  window: "readonly",
  document: "readonly",
  navigator: "readonly",
  fetch: "readonly",
  setInterval: "readonly",
  localStorage: "readonly",
  URLSearchParams: "readonly",
  Notification: "readonly",
  atob: "readonly",
});

/**
 * @brief Service Worker globals referenced by `src/eastronsdmmonitor/service/web/sw.js` (DES-125).
 */
const SERVICE_WORKER_GLOBALS = Object.freeze({
  self: "readonly",
  caches: "readonly",
  fetch: "readonly",
  URL: "readonly",
  atob: "readonly",
});

/**
/**
 * @brief Node.js globals referenced by the JavaScript test `tests/status_application.test.js`.
 * @details CommonJS module scope plus the macrotask scheduler used to flush the scripted polls.
 */
const NODE_TEST_GLOBALS = Object.freeze({
  require: "readonly",
  __dirname: "readonly",
  setImmediate: "readonly",
  Buffer: "readonly",
  URLSearchParams: "readonly",
  atob: "readonly",
});

/**
 * @brief Language options of the embedded status application.
 * @details `sourceType: "script"` mirrors the `<script src="/app.js">` delivery of REQ-069 (top-level
 *          declarations share the classic script scope, no module wrapper).
 */
const SCRIPT_LANGUAGE = Object.freeze({
  ecmaVersion: "latest",
  sourceType: "script",
  globals: BROWSER_GLOBALS,
});

/**
 * @brief Rule set equal to `js.configs.recommended` of `@eslint/js` 10.0.1.
 * @details Sixty-four rules, each at severity `error`; the identifiers are listed in the
 *          alphabetical order of the upstream object so the set is diffable against the package.
 *          `no-unused-vars` and `no-undef` are part of this set.
 */
const RECOMMENDED_RULES = Object.freeze({
  "constructor-super": "error",
  "for-direction": "error",
  "getter-return": "error",
  "no-async-promise-executor": "error",
  "no-case-declarations": "error",
  "no-class-assign": "error",
  "no-compare-neg-zero": "error",
  "no-cond-assign": "error",
  "no-const-assign": "error",
  "no-constant-binary-expression": "error",
  "no-constant-condition": "error",
  "no-control-regex": "error",
  "no-debugger": "error",
  "no-delete-var": "error",
  "no-dupe-args": "error",
  "no-dupe-class-members": "error",
  "no-dupe-else-if": "error",
  "no-dupe-keys": "error",
  "no-duplicate-case": "error",
  "no-empty": "error",
  "no-empty-character-class": "error",
  "no-empty-pattern": "error",
  "no-empty-static-block": "error",
  "no-ex-assign": "error",
  "no-extra-boolean-cast": "error",
  "no-fallthrough": "error",
  "no-func-assign": "error",
  "no-global-assign": "error",
  "no-import-assign": "error",
  "no-invalid-regexp": "error",
  "no-irregular-whitespace": "error",
  "no-loss-of-precision": "error",
  "no-misleading-character-class": "error",
  "no-new-native-nonconstructor": "error",
  "no-nonoctal-decimal-escape": "error",
  "no-obj-calls": "error",
  "no-octal": "error",
  "no-prototype-builtins": "error",
  "no-redeclare": "error",
  "no-regex-spaces": "error",
  "no-self-assign": "error",
  "no-setter-return": "error",
  "no-shadow-restricted-names": "error",
  "no-sparse-arrays": "error",
  "no-this-before-super": "error",
  "no-unassigned-vars": "error",
  "no-undef": "error",
  "no-unexpected-multiline": "error",
  "no-unreachable": "error",
  "no-unsafe-finally": "error",
  "no-unsafe-negation": "error",
  "no-unsafe-optional-chaining": "error",
  "no-unused-labels": "error",
  "no-unused-private-class-members": "error",
  "no-unused-vars": "error",
  "no-useless-assignment": "error",
  "no-useless-backreference": "error",
  "no-useless-catch": "error",
  "no-useless-escape": "error",
  "no-with": "error",
  "preserve-caught-error": "error",
  "require-yield": "error",
  "use-isnan": "error",
  "valid-typeof": "error",
});

/**
 * @brief Configuration array: one object per linted JavaScript surface, sharing the rule set.
 * @details Object order follows the static-check operand order (`src`, then `tests`).
 */
export default [
  {
    name: "eastronsdmmonitor/status-application",
    files: ["src/**/*.js"],
    ignores: ["src/**/sw.js"],
    languageOptions: SCRIPT_LANGUAGE,
    rules: { ...RECOMMENDED_RULES },
  },
  {
    name: "eastronsdmmonitor/service-worker",
    files: ["src/**/sw.js"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "script",
      globals: SERVICE_WORKER_GLOBALS,
    },
    rules: { ...RECOMMENDED_RULES },
  },
  {
    name: "eastronsdmmonitor/status-application-test",
    files: ["tests/**/*.js"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "commonjs",
      globals: NODE_TEST_GLOBALS,
    },
    rules: { ...RECOMMENDED_RULES },
  },
];
