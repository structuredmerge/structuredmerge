#!/usr/bin/env node
// Development gate for the generated Node binding. It loads the locally built
// napi addon through both package entry points and runs real kernel merges.
// It neither publishes nor claims the release-platform matrix.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const packageDir = path.join(root, "crates", "structuredmerge-core-node");
const core = createRequire(import.meta.url)(packageDir);
const esm = await import(pathToFileURL(path.join(packageDir, "index.mjs")).href);

for (const name of ["executeOperation", "executeOperationAsync", "operationProfileCatalog", "registerLanguagePackParser", "mergeYamlTemplate"]) {
  assert.equal(typeof core[name], "function", `CommonJS entry exports ${name}`);
  assert.equal(typeof esm[name], "function", `ESM entry exports ${name}`);
}

const limits = { maxBatchItems: 3, maxInputBytes: 64 * 1024 * 1024, maxNodes: 1_000_000, maxDiagnostics: 1000 };

const source = (role, content) => ({
  sourceId: role,
  role,
  content,
  encoding: "utf-8",
  byteLength: Buffer.byteLength(content),
  sha256: createHash("sha256").update(content).digest("hex"),
  extra: {},
});

// Parser ids are process-global; register once.
const parser = core.registerLanguagePackParser("node-smoke.json", "json");
const request = (operation, policy, sources) => {
  return {
    schema: "structuredmerge.operation-request/v1",
    requestId: `node-smoke-${operation}`,
    operation: { operation, policy },
    providerSelection: {
      providerId: "kernel.json",
      family: "json",
      dialect: "json",
      profileId: "kernel.json.nested.v1",
      requiredCapabilities: [operation],
      extra: {},
    },
    parserSelection: { backend: parser.id, preference: [], requiredCapabilities: [], extra: {} },
    sources,
    extensions: [],
    metadata: {},
    extra: {},
  };
};

const families = new Set(core.operationProfileCatalog().profiles.map((profile) => profile.family));
for (const family of ["json", "yaml", "typescript", "rust", "go", "bash", "python", "toml", "rbs", "markdown", "ruby"]) {
  assert.ok(families.has(family), `operation catalog lists ${family}`);
}

// Directional merge keeps current's bytes and copies the template-only key.
const merge2 = core.executeOperation(
  request(
    "merge2",
    { directional_merge: "template-into-current", render_policy: "source-preserving" },
    {
      incoming: source("incoming", '{\n  "a": 1,\n  "b": 2\n}\n'),
      current: source("current", '{\n    "a": 5\n}\n'),
    },
  ),
  limits,
);
assert.equal(merge2.ok, true);
assert.equal(merge2.output, '{\n    "a": 5,\n  "b": 2\n}\n');
assert.equal(merge2.verification.outputReparsed, true);

// The async form crosses the napi thread pool and returns the same bytes.
const merge2Async = await core.executeOperationAsync(
  request(
    "merge2",
    { directional_merge: "template-into-current", render_policy: "source-preserving" },
    {
      incoming: source("incoming", '{\n  "a": 1,\n  "b": 2\n}\n'),
      current: source("current", '{\n    "a": 5\n}\n'),
    },
  ),
  limits,
);
assert.equal(merge2Async.output, merge2.output);

// Three-way merge takes non-overlapping edits from both sides, CRLF intact.
const merge3 = core.executeOperation(
  request(
    "merge3",
    { render_policy: "source-preserving", fallback_policy: "none" },
    {
      base: source("base", '{\r\n  "a": 1,\r\n  "b": 1\r\n}\r\n'),
      ours: source("ours", '{\r\n  "a": 2,\r\n  "b": 1\r\n}\r\n'),
      theirs: source("theirs", '{\r\n  "a": 1,\r\n  "b": 3\r\n}\r\n'),
    },
  ),
  limits,
);
assert.equal(merge3.ok, true);
assert.equal(merge3.output, '{\r\n  "a": 2,\r\n  "b": 3\r\n}\r\n');
assert.equal(merge3.verification.baseParticipated, true);

// YAML needs no host parser: template-only keys are added, destination wins.
const yaml = core.mergeYamlTemplate("title: Template\nadded: 1\n", "title: Current\n", limits);
assert.equal(yaml.ok, true);
assert.equal(yaml.output, "title: Current\nadded: 1\n");

// Invalid requests surface as JavaScript errors, not process aborts.
assert.throws(() => core.executeOperation({ schema: "structuredmerge.operation-request/v1" }, limits), /requestId/);

console.log("structuredmerge-core node binding: ok");
