// node docs/site/check.js: every language has every text of the page, and as many functions in each group.
const fs = require("fs"), assert = require("assert");
const read = name => fs.readFileSync(`${__dirname}/${name}`, "utf8");
const TEXT = new Function(read("lang.js") + "; return TEXT")(), GROUPS = new Function(read("main.js").match(/const GROUPS = \[[^]*?\n\];/)[0] + "; return GROUPS")();
const keys = [...new Set([...read("../index.html").matchAll(/data-t(?:-alt|-label)?="(\w+)"/g)].map(m => m[1])), "groups"].sort();
for (const [code, text] of Object.entries(TEXT)) {
  assert.deepEqual(Object.keys(text).sort(), keys, code);
  assert.deepEqual(text.groups.map(g => g[2].length), GROUPS.map(g => g[3].length), code);
}
console.log(Object.keys(TEXT).length + 1, "languages,", keys.length, "texts");
