import test from "node:test";
import assert from "node:assert/strict";
import { rank, Budget, permission, validateKit } from "../src/router.mjs";
const base = {
  quality: 0.9,
  retry: 0,
  allowed: true,
  available: true,
  seconds: 10,
};
const a = { ...base, id: "codex", work: 1600, transfer: 200 };
const b = { ...base, id: "agy", work: 900, transfer: 1000 };
const opts = { budget: 2500, current: "codex" };
test("aktarımı hesaba katar", () => {
  assert.equal(rank([a, b], opts)[0].id, "codex");
  assert.equal(rank([a, { ...b, transfer: 200 }], opts)[0].id, "agy");
});
test("ucuz ama yetersiz aday elenir", () =>
  assert.equal(
    rank([a, { ...b, work: 5, transfer: 0, quality: 0.4 }], opts)[0].id,
    "codex",
  ));
test("bütçeye sığmayan işler bekler", () =>
  assert.ok(rank([a, b], { ...opts, budget: 5 }).every((x) => x.blocked)));
test("paralel rezervasyon", () => {
  let x = new Budget(2000);
  assert.ok(x.reserve("a", 1600));
  assert.ok(!x.reserve("b", 700));
  x.settle("a", 1200);
  assert.ok(x.reserve("b", 700));
  assert.equal(x.free, 100);
});
test("yasak bütün izinlerden öncelikli", () => {
  assert.equal(permission("push", { push: "allow" }, { push: "deny" }), "deny");
  assert.equal(permission("push", { push: "ask" }, { push: "allow" }), "ask");
});
test("geçersiz kit reddedilir", () =>
  assert.throws(() => validateKit({ version: 1 })));
