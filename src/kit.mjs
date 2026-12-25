const bytes = (s) => new TextEncoder().encode(s).length;
function terms(text) {
  return new Set(
    text
      .replace(/([a-z])([A-Z])/g, "$1 $2")
      .toLowerCase()
      .match(/[\p{L}\d]{3,}/gu)
      ?.filter(
        (x) =>
          ![
            "bam",
            "the",
            "bir",
            "için",
            "src",
            "com",
            "java",
            "tsx",
            "name",
            "description",
            "skill",
            "rules",
          ].includes(x),
      ) || [],
  );
}
export function suggest(docs, query, limit) {
  const q = terms(query);
  const scored = docs
    .map((d, i) => {
      const title = terms(d.name),
        intro = terms(d.text.slice(0, 450));
      let score = 0;
      for (const t of q) score += title.has(t) ? 5 : intro.has(t) ? 1 : 0;
      if (d.kind === "workflows" || d.kind === "agents")
        score = query.includes("/" + d.name) ? 100 : 0;
      return { i, score, cost: bytes(d.text) + bytes(d.name) + 40 };
    })
    .sort((a, b) => b.score - a.score || a.cost - b.cost);
  const picks = [];
  for (const s of scored)
    if (s.score >= 2 && s.cost <= limit && picks.length < 4) {
      limit -= s.cost;
      picks.push(s.i);
    }
  return picks;
}
