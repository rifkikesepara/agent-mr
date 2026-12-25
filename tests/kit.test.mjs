import { test } from "node:test";
import assert from "node:assert/strict";
import { suggest } from "../src/kit.mjs";
const docs = [
  { kind: "skills", name: "api-patterns", text: "RestController" },
  { kind: "rules", name: "entity-model", text: "database" },
  { kind: "workflows", name: "deploy", text: "release" },
];
test("Kit önerisi görev ve bütçeye uyar", () => {
  assert.deepEqual(suggest(docs, "UserEntity.java", 1000), [1]);
  assert.deepEqual(suggest(docs, "api", 10), []);
  assert.deepEqual(suggest(docs, "deploy", 1000), []);
  assert.deepEqual(suggest(docs, "/deploy", 1000), [2]);
});
