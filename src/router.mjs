// Shared deterministic policy for local scheduling. No model calls.
export function permission(action, project = {}, kit = {}, defaults = {}) {
  const values = [project, kit, defaults].map((p) => p[action]);
  if (values.includes("deny")) return "deny";
  return values.find((v) => ["ask", "allow"].includes(v)) ?? "ask";
}
export function rank(agents, { budget, minQuality = 0.8, current = null }) {
  return agents
    .map((a) => {
      const total = Math.ceil(
        a.work + a.retry + (current === a.id ? 0 : a.transfer),
      );
      const blocked = !a.available
        ? "CLI bulunamadı"
        : !a.allowed
          ? "İzin yok"
          : a.quality < minQuality
            ? "Kalite eşiği"
            : total > budget
              ? "Bütçe aşıldı"
              : null;
      return { ...a, total, blocked };
    })
    .sort(
      (a, b) =>
        Number(!!a.blocked) - Number(!!b.blocked) ||
        a.total - b.total ||
        a.seconds - b.seconds ||
        Number(current === b.id) - Number(current === a.id),
    );
}
export class Budget {
  constructor(limit) {
    this.free = limit;
    this.active = new Map();
  }
  reserve(id, amount) {
    if (
      !Number.isSafeInteger(amount) ||
      amount <= 0 ||
      this.active.has(id) ||
      amount > this.free
    )
      return false;
    this.active.set(id, amount);
    this.free -= amount;
    return true;
  }
  settle(id, used) {
    if (!this.active.has(id) || !Number.isSafeInteger(used) || used < 0)
      throw Error("Geçersiz kullanım");
    this.free += this.active.get(id) - used;
    this.active.delete(id);
  }
}
export function validateKit(k) {
  if (
    !k ||
    k.version !== 1 ||
    typeof k.name !== "string" ||
    !k.name.trim() ||
    !Array.isArray(k.rules) ||
    !k.rules.every((v) => typeof v === "string") ||
    !k.roles?.implement?.length ||
    !Object.values(k.roles).every(
      (r) =>
        Array.isArray(r) &&
        r.every((x) => ["codex", "claude", "agy"].includes(x)),
    ) ||
    !["tokens", "depth", "parallel"].every(
      (f) => Number.isSafeInteger(k.limits?.[f]) && k.limits[f] > 0,
    ) ||
    !Object.values(k.permissions ?? {}).every((v) =>
      ["allow", "ask", "deny"].includes(v),
    )
  )
    throw Error("Kit sürümünü, rollerini, izinleri ve sınırları kontrol et.");
  return k;
}
