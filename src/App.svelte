<script lang="ts">
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
  import {
    Inbox,
    ListChecks,
    Boxes,
    Settings2,
    Cpu,
    GitMerge,
    Search,
    RefreshCw,
    Plus,
    ChevronRight,
    MessageSquare,
    GitBranch,
    Check,
    X,
    Sparkles,
    FolderGit2,
    Link2,
    Activity,
    Pencil,
    AlertCircle,
    Trash2,
    ChevronDown,
  } from "@lucide/svelte";
  import { parse, stringify } from "yaml";
  import initial from "../kits/default.yaml?raw";
  import { marked } from "marked";
  import DOMPurify from "dompurify";
  import { suggest } from "./kit.mjs";
  import { rank, validateKit, permission } from "./router.mjs";
  import logo from "../logo.svg";
  import { examples } from "./sample";
  const desktop = isTauri();
  let autoCommit = $state(false);
  const nav = [
    { id: "Gelen kutusu", icon: Inbox },
    { id: "Görevler", icon: ListChecks },
    { id: "Agent Kit", icon: Boxes },
    { id: "Sağlayıcılar", icon: Cpu },
    { id: "Ayarlar", icon: Settings2 },
  ];
  let page = $state("Gelen kutusu"),
    busy = $state(""),
    error = $state(""),
    notice = $state("");
  let accounts = $state<any[]>([]),
    account = $state(0),
    rows = $state<any[]>([]),
    selected = $state<any>(null),
    threads = $state<any[]>([]),
    thread = $state(0);
  let tasks = $state<any[]>([]),
    providers = $state<Record<string, string>>({}),
    kitText = $state(initial),
    kits = $state([initial]),
    kitIdx = $state(0);
  let kit = $derived(validateKit(parse(kits[kitIdx])));
  type Doc = { kind: string; name: string; text: string };
  let folder = $state(""),
    docs = $state<Doc[]>([]),
    picks = $state<number[]>([]),
    searchDoc = $state("");
  let guidance = $derived(
    [
      kit.rules.join("\n"),
      ...picks.map((i) => `[${docs[i].kind}/${docs[i].name}]\n${docs[i].text}`),
    ].join("\n"),
  );
  function recommend() {
    picks = suggest(
      docs,
      [file, selected?.title, active?.body, cmd, jira].join(" "),
      Math.min(
        16000,
        kit.limits.tokens * 2,
        47000 - new TextEncoder().encode(old).length,
      ),
    );
  }
  async function scan(path: string) {
    return invoke<Doc[]>("scan_kit", { root: path });
  }
  async function linkKit() {
    const path = folder
      .trim()
      .replace(/^"|"$/g, "")
      .replace(/[\\/]+$/, "");
    const name = path
      .split(/[\\/]/)
      .filter((x) => x !== ".claude")
      .pop();
    if (!name || kits.some((t) => parse(t).name === name))
      throw Error(
        "Bu ad zaten kullanılıyor. Mevcut kiti seçin veya farklı bir klasör kullanın.",
      );
    const items = await scan(path);
    kitText = stringify({ ...parse(initial), name, folder: path });
    await saveKit();
    folder = "";
    notice = name + " eklendi · " + items.length + " belge";
  }
  let commitEnabled = $derived(
    autoCommit && permission("commit", {}, kit.permissions) !== "deny",
  );
  let modal = $state(""),
    host = $state("https://gitlab.com"),
    user = $state(""),
    token = $state(""),
    filter = $state(""),
    tab = $state("Tümü"),
    jira = $state(""),
    key = $state(""),
    site = $state(""),
    email = $state(""),
    jt = $state("");
  let projects = $state<Record<string, string>>({}),
    root = $state(""),
    file = $state(""),
    old = $state(""),
    draft = $state<any>(null),
    edit = $state(false),
    agent = $state(""),
    cmd = $state(""),
    taskOpen = $state<any>(null);
  let acc = $derived(accounts[account]),
    demo = $derived(!acc),
    active = $derived(threads[thread]),
    source = $derived(demo ? examples : rows);
  let visible = $derived(
    source.filter(
      (r) =>
        (tab === "Tümü" || tab === r.source) &&
        (r.title + " " + r.repo + " " + r.id)
          .toLocaleLowerCase("tr")
          .includes(filter.toLocaleLowerCase("tr")),
    ),
  );
  let project = $derived(
    JSON.stringify([acc?.host, acc?.user, selected?.repo]),
  );
  let spent = $derived(tasks.reduce((n, t) => n + (t.tokens ?? 0), 0));
  let context = $derived(
    [selected?.title, active?.body, file, jira, cmd, guidance]
      .filter(Boolean)
      .join("\n"),
  );
  let estimate = $derived(Math.ceil((context.length + old.length) / 3) + 650);
  let contextSize = $derived(new TextEncoder().encode(context + old).length);
  let candidates = $derived(
    rank(
      kit.roles.implement.map((id: string) => {
        const past = tasks.filter(
          (t) =>
            t.agent === id &&
            t.project === project &&
            t.edit === edit &&
            t.tokens,
        );
        const work = past.length
          ? Math.ceil(past.reduce((n, t) => n + t.tokens, 0) / past.length)
          : estimate;
        return {
          id,
          available: !!providers[id],
          allowed: true,
          work: Math.max(work, estimate),
          transfer: 0,
          retry: 0,
          seconds: 0,
          quality: 1,
        };
      }),
      { budget: kit.limits.tokens },
    ),
  );
  let chosen = $derived(agent || candidates.find((a) => !a.blocked)?.id);
  let used = $state(0),
    depth = $state(0),
    reviews = $state<any[]>([]),
    lead = $state(""),
    mode = $state("review");
  let nextContext = $derived(
    [
      mode === "test"
        ? "Öneriyi sınayacak test senaryolarını yaz."
        : "Öneriyi bağımsız incele ve somut riskleri belirt.",
      selected?.title,
      active?.body,
      cmd,
      jira,
      guidance,
      draft?.summary,
      draft?.before,
      draft?.after,
    ]
      .filter(Boolean)
      .join("\n"),
  );
  let ranked = $derived(
    rank(
      [...new Set<string>(kit.roles[mode] || [])].map((id) => {
        const samples = tasks.filter(
          (t) => t.agent === id && t.project === project && t.role === mode,
        );
        const measured = samples.filter((t) => t.tokens > 0);
        const failures = samples.filter((t) => t.failed).length;
        const baseline = 600 + Math.ceil(nextContext.length / 3);
        const work = measured.length
          ? Math.max(
              baseline,
              Math.ceil(
                measured.reduce((sum, t) => sum + t.tokens, 0) /
                  measured.length,
              ),
            )
          : baseline;
        return {
          id,
          available: !!providers[id],
          allowed:
            permission("delegate", {}, kit.permissions) !== "deny" &&
            permission("analyze", {}, kit.permissions) !== "deny",
          work,
          transfer: 0,
          retry: Math.ceil((work * failures) / Math.max(samples.length, 1)),
          quality: samples.length >= 4 ? 1 - failures / samples.length : 1,
          seconds: measured.length
            ? measured.reduce((s, t) => s + (t.seconds || 0), 0) /
              measured.length
            : 0,
        };
      }),
      { budget: kit.limits.tokens - used, current: lead },
    ),
  );
  let viable = $derived(ranked.filter((r) => !r.blocked));
  async function delegate(parallel: boolean) {
    if (depth >= kit.limits.depth || !viable.length)
      throw Error("Uygun ajan veya devir hakkı yok");
    const picks = viable.slice(0, parallel ? kit.limits.parallel : 1);
    const total = picks.reduce((n, v) => n + v.total, 0);
    if (total + used > kit.limits.tokens)
      throw Error("Paralel işler kalan bütçeye sığmıyor");
    depth++;
    const prompt = nextContext,
      role = mode;
    const outcomes = await Promise.all(
      picks.map(async (a) => {
        const start = Date.now();
        let output: any;
        try {
          output = await invoke("analyze", {
            agent: a.id,
            context: prompt,
            old: "",
            edit: false,
          });
        } catch (e) {
          output = { summary: String(e), failed: true };
        }
        return {
          ...output,
          agent: a.id,
          role,
          project,
          repo: selected.repo,
          title: selected.title,
          when: Date.now(),
          seconds: (Date.now() - start) / 1000,
          estimate: a.total,
        };
      }),
    );
    used += outcomes.reduce((sum, t) => sum + (t.tokens ?? t.estimate), 0);
    reviews = [...reviews, ...outcomes];
    tasks = [...outcomes, ...tasks].slice(0, 150);
    await persist();
  }
  const label: Record<string, string> = {
    codex: "Codex",
    claude: "Claude Code",
    agy: "Antigravity",
  };
  function close() {
    modal = "";
    error = "";
    token = "";
    jt = "";
    old = "";
    draft = null;
  }
  function go(p: string) {
    page = p;
    error = "";
    notice = "";
    taskOpen = null;
    if (p === "Agent Kit") kitText = kits[kitIdx];
  }
  async function work(name: string, fn: () => Promise<void>) {
    if (busy) return;
    error = "";
    notice = "";
    busy = name;
    try {
      await fn();
    } catch (e) {
      error = String(e);
    } finally {
      busy = "";
    }
  }
  async function persist() {
    let value = JSON.stringify({
      accounts,
      account,
      tasks: tasks.slice(0, 150),
      kits,
      kitIdx,
      projects,
      autoCommit,
      autoUpdate,
      workspaces,
      reviewHistory,
      automaticGroups,
    });
    if (desktop) await invoke("save", { value });
    else localStorage.setItem("agentmr", value);
  }
  async function probe() {
    if (desktop) providers = await invoke("probe");
  }
  const cliPackages: Record<string, string> = {
    agy: "Google.AntigravityCLI",
    codex: "OpenAI.Codex",
    claude: "Anthropic.ClaudeCode",
  };
  let installId = $state(""),
    linkedJira = $state<any>(null),
    shareError = $state(""),
    version = $state(""),
    available = $state(""),
    autoUpdate = $state(false),
    checking = $state(false),
    updateInfo = $state("Henüz kontrol edilmedi.");
  let linkedGit = $derived(accounts.find((a) => a.mesai));
  async function refreshShare() {
    if (!desktop) return false;
    let links: any[] = [];
    shareError = "";
    try {
      links = await invoke<any[]>("mesai_accounts");
    } catch (e) {
      shareError = String(e);
    }
    linkedJira = links.find((a) => a.service === "jira") ?? null;
    const previous = acc;
    const git = links.filter((a) => a.service === "gitlab");
    const local = accounts.filter((a) => !a.mesai);
    const next = [
      ...local,
      ...git.filter(
        (a) => !local.some((l) => l.host === a.host && l.user === a.user),
      ),
    ];
    const index = next.findIndex(
      (a) => a.host === previous?.host && a.user === previous?.user,
    );
    accounts = next;
    account = Math.max(0, index);
    if (index < 0 && (previous || acc)) {
      selected = null;
      rows = [];
      threads = [];
      return true;
    }
    return false;
  }
  async function refreshOnFocus() {
    if (!desktop || busy || modal) return;
    await work("Bağlantılar", async () => {
      if (await refreshShare()) await sync();
    });
  }
  async function checkUpdates(atStartup = false) {
    if (!desktop || checking) return;
    checking = true;
    try {
      updateInfo = "GitHub kontrol ediliyor…";
      available =
        (await invoke<string | null>("update", { install: null })) || "";
      updateInfo = available
        ? "Yeni sürüm · v" + available
        : "Güncelsin · v" + version;
      if (atStartup && autoUpdate && available && !modal) await installUpdate();
    } catch (e) {
      updateInfo = String(e);
    } finally {
      checking = false;
    }
  }
  async function installUpdate() {
    updateInfo = "Paket indiriliyor ve imza kontrol ediliyor…";
    try {
      await invoke("update", { install: available });
    } catch (e) {
      updateInfo = String(e);
    }
  }
  async function installCli() {
    const id = installId;
    await invoke("install_cli", { agent: id });
    await probe();
    close();
    notice = providers[id]
      ? label[id] +
        " kuruldu. Oturum açmak için terminalde " +
        id +
        " komutunu çalıştır."
      : "Kurulum tamamlandı. PATH güncellemesi için uygulamayı yeniden başlat.";
  }
  onMount(() => {
    const timer = setInterval(() => {
      if (desktop && automaticGroup && !busy && !modal) {
        void work("Grup MR’ları denetleniyor", scanWorkspace);
        return;
      }
      if (
        selected?.source === "GitLab" &&
        !demo &&
        !busy &&
        !modal &&
        page === nav[0].id
      )
        void detectHead();
    }, 60000);
    void work("Açılıyor", async () => {
      const s = JSON.parse(
        desktop
          ? await invoke<string>("load")
          : localStorage.getItem("agentmr") || "{}",
      );
      accounts = s.accounts || [];
      account = s.account || 0;
      tasks = s.tasks || [];
      kits = s.kits || [initial];
      kitIdx = s.kitIdx || 0;
      kitText = kits[kitIdx];
      projects = s.projects || {};
      autoCommit = s.autoCommit === true;
      autoUpdate = s.autoUpdate === true;
      workspaces = s.workspaces || {};
      reviewHistory = s.reviewHistory || {};
      automaticGroups = s.automaticGroups || {};
      if (desktop) {
        version = await getVersion();
        await refreshShare();
        if (autoUpdate) await checkUpdates(true);
        else void checkUpdates();
      }
      await probe();
      if (acc) await sync();
    });
    return () => clearInterval(timer);
  });
  function api(
    a: any,
    op: string,
    secret = "",
    r: any = {},
    card = "",
    payload?: object,
  ) {
    if (!desktop)
      throw Error(
        "Hesap ve CLI bağlantıları için AgentMR masaüstü uygulamasını açın.",
      );
    return invoke<any>("request", {
      ...a,
      op,
      token: secret,
      repo: r.repo || "",
      id: r.id || 0,
      key: card,
      payload,
    });
  }
  async function sync() {
    if (acc) {
      const previous = selected;
      rows =
        workspace && gitlabAccount
          ? await api(acc, "group", "", { repo: workspace })
          : await api(acc, "list");
      if (
        previous &&
        rows.some((r) => r.id === previous.id && r.repo === previous.repo)
      )
        await detectHead();
      else {
        selected = null;
        threads = [];
      }
    } else
      notice =
        "Örnek veriler gösteriliyor. Kendi incelemelerini görmek için hesap bağla.";
  }
  async function connect() {
    const a = { host: new URL(host).origin, user: user.trim() };
    if (!a.user || !token.trim()) throw Error("Hesap adı ve token girin.");
    const data = await api(a, "list", token.trim());
    accounts = [
      a,
      ...accounts.filter((x) => x.host !== a.host || x.user !== a.user),
    ];
    account = 0;
    rows = data;
    selected = null;
    close();
    await persist();
    go(nav[0].id);
  }
  async function openReview(r: any) {
    selected = r;
    thread = 0;
    threads = [];
    root = projects[project] || "";
    jira = "";
    key = (r.branch + " " + r.title).match(/[A-Z][A-Z0-9]+-\d+/)?.[0] || "";
    cmd = "";
    expanded = false;
    publishAfterReview = false;
    latestHead = "";
    reviewHead = "";
    evidence = null;
    feedback = {};
    threads = demo ? r.threads : await api(acc, "threads", "", r);
    reviewHead =
      threads[0]?.sha ||
      r.sha ||
      (r.source === "GitLab" && !demo ? await api(acc, "head", "", r) : "");
  }
  let workspaces = $state<Record<string, string>>({}),
    workspaceInput = $state("");
  let workspaceKey = $derived(JSON.stringify([acc?.host, acc?.user]));
  let workspace = $derived(workspaces[workspaceKey] || "");
  let automaticGroups = $state<Record<string, boolean>>({});
  let groupKey = $derived(JSON.stringify([workspaceKey, workspace]));
  let automaticGroup = $derived(
    !!workspace && automaticGroups[groupKey] === true,
  );
  const skippedAutomatic = new Set<string>();
  let gitlabAccount = $derived(!!acc && acc.host !== "https://github.com");
  let expanded = $state(false),
    reviewHead = $state(""),
    latestHead = $state("");
  let reviewHistory = $state<
    Record<string, { sha: string; summary: string; published?: boolean }>
  >({});
  let reviewKey = $derived(
    JSON.stringify([acc?.host, acc?.user, selected?.repo, selected?.id]),
  );
  let previousReview = $derived(reviewHistory[reviewKey]);
  let feedback = $state<Record<string, { sha: string; summary: string }>>({});
  let evidence = $state<any>(null);
  let reviewProvider = $state("");
  let publishAfterReview = $state(false);
  let monitorId = 0;
  async function setWorkspace(useGroup: boolean) {
    const input = workspaceInput.trim();
    const url = useGroup ? new URL(input) : null;
    if (
      url &&
      (url.origin !== acc.host ||
        url.username ||
        url.password ||
        url.search ||
        url.hash)
    )
      throw Error("Bağlı GitLab sunucusundaki grubun tam adresini girin.");
    const group = url?.pathname.replace(/^\/+|\/+$/g, "") || "";
    if (useGroup && !group) throw Error("GitLab grup yolu gerekli.");
    const result = group
      ? await api(acc, "group", "", { repo: group })
      : await api(acc, "list");
    workspaces[workspaceKey] = group;
    rows = result;
    workspaceInput = "";
    selected = null;
    threads = [];
    await persist();
  }
  async function detectHead() {
    if (!selected || demo || selected.source !== "GitLab") return;
    const r = selected,
      accountAtStart = acc,
      request = ++monitorId;
    try {
      const sha = await api(acc, "head", "", r);
      if (request === monitorId && selected === r && acc === accountAtStart)
        latestHead = sha === reviewHead ? "" : sha;
    } catch {
      /* Manual refresh displays connection errors. */
    }
  }
  function markdown(body: string) {
    return DOMPurify.sanitize(marked.parse(body, { async: false }), {
      ALLOWED_TAGS: [
        "p",
        "br",
        "pre",
        "code",
        "strong",
        "em",
        "del",
        "ul",
        "ol",
        "li",
        "blockquote",
        "hr",
        "table",
        "thead",
        "tbody",
        "tr",
        "td",
        "th",
        "h1",
        "h2",
        "h3",
        "h4",
        "input",
      ],
      ALLOWED_ATTR: ["type", "checked", "disabled", "start"],
    });
  }
  async function chooseThread(i: number) {
    thread = i;
    evidence = null;
    if (!demo && selected.source === "GitLab" && active?.path && reviewHead) {
      const selectedThread = active;
      const result = await getEvidence(selectedThread);
      if (active === selectedThread) evidence = result;
    }
  }
  async function reloadReview() {
    const wide = expanded;
    const activeId = active?.id;
    await openReview(selected);
    expanded = wide;
    const index = threads.findIndex((t) => t.id && t.id === activeId);
    if (index >= 0) thread = index;
  }
  function getEvidence(t: any) {
    return api(acc, "evidence", "", selected, "", {
      sha: reviewHead,
      path: t.path,
      line: t.line,
      positionSha: t.positionSha,
    });
  }
  function bounded(value: string, limit: number) {
    const encoder = new TextEncoder();
    if (encoder.encode(value).length <= limit) return value;
    return (
      new TextDecoder().decode(encoder.encode(value).slice(0, limit)) +
      "\n[Bağlam kısaltıldı]"
    );
  }
  async function reviewAnalyze(mode: string, data: object) {
    const agent =
      reviewProvider || kit.roles.implement.find((id: string) => providers[id]);
    if (!agent || permission("analyze", {}, kit.permissions) === "deny")
      throw Error("İzinli ve kurulu bir CLI gerekli.");
    const context = bounded(
      JSON.stringify(data),
      Math.min(42000, Math.max(1000, (kit.limits.tokens - 650) * 3)),
    );
    const result = await invoke<any>("analyze", {
      agent,
      context,
      old: "",
      edit: false,
      reviewMode: mode,
    });
    return result.summary as string;
  }
  async function runMrReview(publish: boolean) {
    await generateReview(selected, reviewHead, threads);
    if (publish) await publishReview();
  }
  async function generateReview(mr: any, sha: string, comments: any[]) {
    const diff = await api(acc, "diff", "", mr, "", { sha });
    if (!diff.files.some((f: any) => f.diff))
      throw Error("İncelemek için okunabilir bir kod farkı bulunamadı.");
    const notes = comments
      .filter((t) => !t.resolved && !t.body.includes("<!-- agentmr-review:"))
      .map((t) => ({ path: t.path, body: bounded(t.body, 800) }));
    const summary = await reviewAnalyze("mr", {
      title: mr.title,
      sha,
      diff,
      existingNotes: notes.slice(0, 16),
      rules: kit.rules,
    });
    const key = keyFor(mr);
    reviewHistory[key] = { sha, summary, published: false };
    await persist();
    return reviewHistory[key];
  }
  function keyFor(mr: any) {
    return JSON.stringify([acc?.host, acc?.user, mr?.repo, mr?.id]);
  }
  async function publishReview() {
    const review = previousReview;
    if (!review || review.sha !== reviewHead || latestHead)
      throw Error("Önce güncel commit’i analiz edin.");
    await sendReview(selected, review);
  }
  async function sendReview(
    mr: any,
    review: { sha: string; summary: string },
    automatic = false,
  ) {
    const result = await api(acc, "post_review", "", mr, "", {
      sha: review.sha,
      body: bounded(review.summary, 6200),
      automatic,
    });
    reviewHistory[keyFor(mr)] = { ...review, published: true };
    await persist();
    notice = result.duplicate
      ? "Bu commit için AgentMR yorumu zaten var."
      : "İnceleme GitLab’a yorum olarak eklendi.";
  }
  async function scanWorkspace() {
    const items = (await api(acc, "group", "", { repo: workspace })) as any[];
    rows = items;
    await detectHead();
    const mr = items.find(
      (r) =>
        r.sha &&
        !r.draft &&
        !skippedAutomatic.has(keyFor(r) + r.sha) &&
        !(
          reviewHistory[keyFor(r)]?.sha === r.sha &&
          reviewHistory[keyFor(r)]?.published
        ),
    );
    if (!mr) return;
    try {
      const previous = reviewHistory[keyFor(mr)];
      const review =
        previous?.sha === mr.sha
          ? previous
          : await generateReview(mr, mr.sha, await api(acc, "threads", "", mr));
      await sendReview(mr, review, true);
    } catch (e) {
      skippedAutomatic.add(keyFor(mr) + mr.sha);
      if (/HTTP (401|403)/.test(String(e))) {
        automaticGroups[groupKey] = false;
        await persist();
      }
      throw e;
    }
  }
  async function checkThreads(all: boolean) {
    const targets = all
      ? threads.filter((t) => t.resolvable && !t.resolved)
      : [active];
    let diff: any;
    for (const t of targets) {
      if (!t?.resolvable || t.resolved) continue;
      const proof = t.path ? await getEvidence(t) : null;
      if (t === active) evidence = proof;
      if (!proof?.code)
        diff ??= await api(acc, "diff", "", selected, "", { sha: reviewHead });
      const summary = await reviewAnalyze("thread", {
        sha: reviewHead,
        comment: t.body,
        path: t.path,
        line: t.line,
        proof,
        diff,
      });
      feedback[t.id] = { sha: reviewHead, summary };
    }
  }
  function src() {
    return {
      root,
      repo: selected.repo,
      host: acc.host,
      sha: active.sha,
      path: file,
    };
  }
  async function prepare(change: boolean) {
    edit = change;
    file = active?.path || "";
    old = "";
    draft = null;
    agent = "";
    picks = [];
    searchDoc = "";
    docs = [];
    if (kit.folder && !demo) {
      docs = await scan(kit.folder);
      recommend();
    }
    modal = "Görev hazırla";
  }
  async function readFile() {
    old = await invoke("preview", { src: src() });
    projects[project] = root;
    await persist();
  }
  async function start() {
    depth = 0;
    reviews = [];
    lead = chosen;
    used = 0;
    if (demo) {
      draft = {
        summary:
          "Örnek öneri · Aynı ödeme anahtarıyla gelen ikinci isteği mevcut sonuçla yanıtla. İki ardışık çağrıda tek kayıt üretildiğini test et.",
        before: "return payments.create(input)",
        after: "return payments.findOrCreate(input.id, input)",
        tokens: null,
      };
      if (selected.id !== 142)
        draft = {
          summary: "Örnek görev · " + active.body,
          before: "",
          after: "",
          tokens: null,
        };
    } else {
      if (permission("analyze", {}, kit.permissions) === "deny")
        throw Error("Kit analiz izni vermiyor.");
      if (!chosen || !candidates.some((a) => a.id === chosen && !a.blocked))
        throw Error("Uygun CLI veya yeterli tahmini bütçe yok.");
      if (edit && !old) throw Error("Önce dosyayı doğrula.");
      const expected = candidates.find((a) => a.id === chosen)!.total;
      draft = await invoke("analyze", { agent: chosen, context, old, edit });
      used = draft.tokens ?? expected;
    }
    tasks = [
      {
        title: selected.title,
        project,
        agent: demo ? "demo" : chosen,
        edit,
        summary: draft.summary,
        tokens: draft.tokens,
        when: Date.now(),
        repo: selected.repo,
        before: draft.before,
        after: draft.after,
      },
      ...tasks,
    ];
    modal = "Öneriyi incele";
    await persist();
  }
  async function apply() {
    if (permission("apply", {}, kit.permissions) === "deny" || demo)
      throw Error("Yazma izni yok");
    await invoke("apply_edit", {
      src: src(),
      old,
      new: draft.new,
      commitBranch: commitEnabled
        ? active.branch || selected.branch || ""
        : null,
    });
    close();
    notice = commitEnabled
      ? "Yerel commit oluşturuldu. Testler çalıştırılmadı."
      : "Dosya güncellendi. Test ve commit bekliyor.";
  }
  async function saveKit() {
    const k = validateKit(parse(kitText, { maxAliasCount: 10 }));
    if (k.folder !== undefined) {
      if (typeof k.folder !== "string")
        throw Error("Klasör yolunu kontrol edin.");
      await scan(k.folder);
    }
    kits = [stringify(k), ...kits.filter((t) => parse(t).name !== k.name)];
    kitIdx = 0;
    kitText = kits[0];
    await persist();
    notice = "Kit kaydedildi.";
  }
  function displayTime(when: string | number) {
    return new Date(when).toLocaleString("tr-TR", {
      day: "numeric",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    });
  }
</script>

<svelte:window
  onfocus={refreshOnFocus}
  onkeydown={(e) => {
    if (e.key === "Escape" && !busy) {
      if (modal) close();
      else selected = null;
    }
  }}
/>
<div class="layout">
  <aside>
    <div class="brand"><img src={logo} alt="" />AgentMR</div>
    <div class="workspace">
      <span class="avatar">{(acc?.user || "Ö").slice(0, 1).toUpperCase()}</span>
      <div>
        <strong>{acc?.user || "Örnek çalışma alanı"}</strong><small
          >{acc?.host.replace("https://", "") || "Yerel önizleme"}</small
        >
      </div>
      <ChevronDown size={14} /><select
        disabled={!!busy}
        aria-label="Hesap"
        value={account}
        onchange={(e) => {
          if (e.currentTarget.value === "add") {
            modal = "Hesap bağla";
            return;
          }
          account = +e.currentTarget.value;
          selected = null;
          threads = [];
          rows = [];
          void work("Yükleniyor", async () => {
            await persist();
            await sync();
          });
        }}
      >
        {#if demo}<option value="0">Örnekler</option
          >{/if}{#each accounts as a, i}<option value={i}
            >{a.user} · {a.host}{a.mesai ? " · MesAI" : ""}</option
          >{/each}<option value="add">+ Hesap bağla</option></select
      >
    </div>
    <p class="caption">ÇALIŞMA ALANI</p>
    {#each nav as item, i}
      {#if i === 2}<p class="caption">YAPILANDIRMA</p>{/if}
      <button
        class={["", { current: page === item.id }]}
        disabled={!!busy}
        onclick={() => {
          go(item.id);
          selected = null;
        }}
        ><item.icon size={18} />{item.id}{#if !i}<span class="count"
            >{source.length}</span
          >{/if}</button
      >
    {/each}
    {#if desktop}
      <button
        disabled={!!busy}
        onclick={() =>
          work("MesAI", async () => {
            await invoke("open_mesai");
          })}><Link2 size={18} />MesAI’yi aç</button
      >
      {#if available}<button class="current" onclick={() => go("Ayarlar")}
          ><RefreshCw size={16} />v{available} hazır</button
        >{/if}
    {/if}
    <div class="foot">
      <div><Activity size={15} />Token kullanımı</div>
      <strong>{spent.toLocaleString("tr-TR")}</strong><small
        >Ölçülen son {tasks.length} görev kaydı</small
      >
    </div>
    <div class="version">
      <i class={["", { online: desktop }]}></i>{desktop
        ? "Masaüstü"
        : "Tarayıcı önizleme"}<span>{version ? "v" + version : ""}</span>
    </div>
  </aside>
  <main>
    <header>
      <div class="crumb">
        <FolderGit2 size={16} /> Çalışma alanı <ChevronRight size={13} />
        <b>{page}</b>
      </div>
      <div class="actions">
        {#if busy}<span class="muted">{busy}…</span>{/if}<button
          disabled={!!busy}
          onclick={() => {
            error = "";
            modal = "Hesap bağla";
          }}><Plus size={16} />Hesap bağla</button
        >
      </div>
    </header>
    <section>
      {#if (error || notice) && !modal}<div
          class={["banner", { bad: !!error }]}
        >
          <AlertCircle size={16} />{error || notice}
        </div>{/if}
      {#if page === nav[0].id}
        <div class="title">
          <div>
            <h1>Gelen kutusu <span>{source.length}</span></h1>
            <p>Açtığın merge ve pull request’lerdeki incelemeler.</p>
          </div>
          <button
            disabled={!!busy}
            onclick={() =>
              work("Eşitleniyor", async () => {
                await refreshShare();
                await sync();
              })}><RefreshCw size={15} />Yenile</button
          >
        </div>
        <div class="tools">
          <div class="tabs">
            {#each ["Tümü", "GitLab", "GitHub"] as f}<button
                class={["", { sel: tab === f }]}
                onclick={() => {
                  tab = f;
                  selected = null;
                }}
                disabled={!!busy}
                >{f}<small
                  >{source.filter((r) => f === "Tümü" || r.source === f)
                    .length}</small
                ></button
              >{/each}
          </div>
          <label class="search"
            ><Search size={16} /><input
              placeholder="Başlık, depo veya numara ara"
              bind:value={filter}
            /></label
          >
        </div>
        {#if gitlabAccount}
          <form
            class="workspace-picker"
            onsubmit={(e) => {
              e.preventDefault();
              void work("Grup alınıyor", () => setWorkspace(true));
            }}
          >
            <input
              aria-label="GitLab grubu"
              placeholder={acc.host + "/grup/alt-grup"}
              bind:value={workspaceInput}
            />
            <button disabled={!!busy || !workspaceInput.trim()}
              >Grup MR’larını göster</button
            >
            {#if workspace}<button
                type="button"
                disabled={!!busy}
                onclick={() =>
                  work("MR’lar alınıyor", () => setWorkspace(false))}
                >Kendi MR’larım</button
              >{/if}
          </form>
          {#if workspace}
            <p class="workspace-path">Grup · {workspace}</p>
            <label class="review-check"
              ><input
                type="checkbox"
                checked={automaticGroup}
                disabled={!!busy}
                onchange={(e) => {
                  automaticGroups[groupKey] = e.currentTarget.checked;
                  skippedAutomatic.clear();
                  void work("Tercih kaydediliyor", persist);
                }}
              />
              Bu gruptaki açık MR’ları otomatik incele ve GitLab’a yorum gönder
            </label>
          {/if}
        {/if}
        <div
          class={[
            "split",
            { detail: !!selected, expanded: !!selected && expanded },
          ]}
        >
          <div class="panel list">
            <div class="listhead">
              <span>İNCELEMELER</span>{#if demo}<span class="sample"
                  >Örnek veri</span
                >{:else}GÜNCELLEME{/if}
            </div>
            {#each visible as r}
              <button
                class={["row", { chosen: selected === r }]}
                disabled={!!busy}
                onclick={() => work("Yorumlar alınıyor", () => openReview(r))}
              >
                <span class={["mr", { pr: r.source === "GitHub" }]}
                  ><GitMerge size={19} /></span
                >
                <div class="rowtext">
                  <strong>{r.title}</strong>
                  <div class="meta">
                    <b>{r.repo}</b><span
                      >{r.source === "GitHub" ? "#" : "!"}{r.id}</span
                    >{#if r.branch}<span class="branch"
                        ><GitBranch size={13} />{r.branch}</span
                      >{/if}
                  </div>
                </div>
                <div class="right">
                  <small>{r.age || displayTime(r.updated)}</small
                  >{#if demo}<span
                      ><MessageSquare size={13} />{r.threads.length}</span
                    >{/if}
                </div>
                <ChevronRight size={15} /></button
              >
            {:else}<div class="empty">
                <Inbox />
                {busy || "Bu görünümde inceleme yok."}
              </div>{/each}
          </div>
          {#if selected}
            <article class="panel review-panel">
              <div class="between">
                <span class="eyebrow"
                  >{selected.source} · {selected.repo} / {selected.id}</span
                ><button class="compact" onclick={() => (expanded = !expanded)}
                  >{expanded ? "Daralt" : "Genişlet"}</button
                ><button
                  disabled={!!busy || demo}
                  onclick={() => work("Yorumlar yenileniyor", reloadReview)}
                  >Yorumları yenile</button
                ><button
                  class="icon"
                  disabled={!!busy}
                  onclick={() => (selected = null)}><X size={16} /></button
                >
              </div>
              <h2>{selected.title}</h2>
              <div class="meta">
                <GitBranch size={14} />{active?.branch ||
                  selected.branch ||
                  "Genel yorumlar"}
              </div>
              {#if latestHead || (previousReview && previousReview.sha !== reviewHead)}
                <div class="banner">
                  Yeni commit · {(latestHead || reviewHead).slice(0, 8)}.
                  İncelemeyi yenile.
                  {#if latestHead}<button
                      disabled={!!busy}
                      onclick={() => work("Güncel MR alınıyor", reloadReview)}
                      >Güncel yorumları yükle</button
                    >{/if}
                </div>
              {/if}
              <hr />
              <div class="review-scroll">
                {#if !demo && selected.source === "GitLab"}
                  <details class="mr-review" open={!!previousReview}>
                    <summary
                      >GitLab incelemesi {reviewHead
                        ? "· " + reviewHead.slice(0, 8)
                        : ""}</summary
                    >
                    <label
                      >İnceleme sağlayıcısı<select bind:value={reviewProvider}>
                        <option value="">Etkin kit sırası</option>
                        {#each kit.roles.implement as id}
                          {#if providers[id]}<option value={id}
                              >{label[id]}</option
                            >{/if}
                        {/each}
                      </select></label
                    >
                    <button
                      disabled={!!busy || !!latestHead}
                      onclick={() =>
                        work("MR analiz ediliyor", () => runMrReview(false))}
                      >MR’ı analiz et</button
                    >
                    {#if workspace}
                      <label class="review-check"
                        ><input
                          type="checkbox"
                          bind:checked={publishAfterReview}
                        />Analiz tamamlanınca GitLab’a yorum gönder</label
                      >
                      {#if publishAfterReview}<button
                          disabled={!!busy || !!latestHead}
                          onclick={() =>
                            work("MR incelenip yorumlanıyor", () =>
                              runMrReview(true),
                            )}>İncele ve yorumla</button
                        >{/if}
                    {/if}
                    {#if previousReview}
                      <div class="rendered">
                        {@html markdown(previousReview.summary)}
                      </div>
                      {#if previousReview.sha !== reviewHead}<small
                          >Önceki commit · {previousReview.sha.slice(
                            0,
                            8,
                          )}</small
                        >{:else if previousReview.published}<small
                          >GitLab’a yayımlandı</small
                        >{:else if workspace}
                        <button
                          disabled={!!busy || !!latestHead}
                          onclick={() =>
                            work("GitLab’a gönderiliyor", publishReview)}
                          >İncelemeyi GitLab’a gönder</button
                        >
                      {/if}
                    {/if}
                  </details>
                {/if}
                <div class="between">
                  <h3>Yorum dizileri</h3>
                  <span class="pill">{threads.length}</span>
                </div>
                {#each threads as t, i}
                  <section class={["thread", { chosen: i === thread }]}>
                    {#if i === thread && evidence?.diff}
                      <details class="thread-diff">
                        <summary
                          >Yorumdan bu yana bu dosyada değişen satırlar</summary
                        >
                        <pre>{evidence.diff}</pre>
                      </details>
                    {/if}
                    <button
                      class="thread-select"
                      aria-pressed={i === thread}
                      disabled={!!busy}
                      onclick={() =>
                        work("Yorum seçiliyor", () => chooseThread(i))}
                    >
                      <div class="between">
                        <b>{t.author || "Kullanıcı"}</b><small
                          >{t.resolved
                            ? "Çözüldü"
                            : t.outdated
                              ? "Eski sürüm"
                              : "Açık"}</small
                        >
                      </div>
                    </button>
                    {#if t.path}<code>{t.path}{t.line ? ":" + t.line : ""}</code
                      >{/if}
                    {#each t.messages || [{ body: t.body }] as message, j}
                      {#if j > 0}<small>{message.author} · Yanıt</small>{/if}
                      <div class="rendered">{@html markdown(message.body)}</div>
                    {/each}
                    {#if feedback[t.id]?.sha === reviewHead}
                      <div class="thread-feedback rendered">
                        {@html markdown(feedback[t.id].summary)}
                      </div>
                    {/if}
                  </section>
                {:else}<p>{busy || "Henüz yorum yok."}</p>{/each}
                {#if active}
                  <label
                    >Jira veya ek bağlam<textarea
                      rows="3"
                      placeholder="Kart açıklamasını buraya yapıştır…"
                      bind:value={jira}
                    ></textarea></label
                  >
                  {#if !demo}<button
                      onclick={() => (modal = "Jira Cloud")}
                      disabled={!!busy}><Link2 size={14} />Kartı getir</button
                    >{/if}
                {/if}
              </div>
              {#if active}
                <div class="actions cta review-actions">
                  {#if !demo && selected.source === "GitLab" && active.resolvable && !active.resolved}
                    <button
                      disabled={!!busy || !!latestHead}
                      onclick={() =>
                        work("Yorum doğrulanıyor", () => checkThreads(false))}
                      >Yorumu doğrula</button
                    >
                  {/if}
                  {#if !demo && selected.source === "GitLab" && threads.some((t) => t.resolvable && !t.resolved)}
                    <button
                      disabled={!!busy || !!latestHead}
                      onclick={() =>
                        work("Açık yorumlar doğrulanıyor", () =>
                          checkThreads(true),
                        )}>Açık yorumları doğrula</button
                    >
                  {/if}
                  <button
                    disabled={!!busy || !!latestHead}
                    onclick={() => work("Hazırlanıyor", () => prepare(false))}
                    ><Sparkles size={15} />Analiz et</button
                  ><button
                    class="primary"
                    disabled={!!busy || active.outdated || !!latestHead}
                    onclick={() => work("Hazırlanıyor", () => prepare(true))}
                    ><Pencil size={15} />Düzeltme öner</button
                  >
                </div>
              {/if}
            </article>
          {/if}
        </div>
      {:else if page === "Görevler"}
        <h1>Görevler</h1>
        <p>Bu cihazda tamamlanan analizler ve değişiklik önerileri.</p>
        {#each tasks as t}
          <article class="panel box">
            <div class="between">
              <h3>{t.title}</h3>
              <small>{displayTime(t.when)}</small>
            </div>
            <p>
              {t.repo} · {label[t.agent] || "Örnek veri"} · {t.tokens ?? "—"} token
            </p>
            <p>{t.summary}</p>
            {#if t.before}<pre class="minus">{t.before}</pre>
              <pre class="plus">{t.after}</pre>{/if}
          </article>
        {:else}<div class="empty panel">
            <ListChecks />Görev oluşturmak için gelen kutusundan bir yorum seç.
          </div>{/each}
      {:else if page === "Agent Kit"}
        <div class="title">
          <h1>Agent Kit</h1>
          <button
            class="primary"
            disabled={!!busy}
            onclick={() => work("Kaydediliyor", saveKit)}
            ><Check size={16} />Kiti kaydet</button
          >
        </div>
        {#if desktop}
          <div class="panel box">
            <label
              >Yerel kit klasörü<input
                placeholder="C:\Repos\ornek-agent-kit"
                bind:value={folder}
              /></label
            >
            <p>
              Depo kökünü veya .claude klasörünü gir. Kurallar, beceriler, iş
              akışları ve ajanlar her görevde yeniden okunur. Betikler
              çalıştırılmaz.
            </p>
            <button
              disabled={!!busy || !folder.trim()}
              onclick={() => work("Kit okunuyor", linkKit)}
              >Klasörden kit ekle</button
            >
          </div>
        {/if}
        <p>
          Yeni bir kit oluşturmak için adı değiştir. Aynı adla kaydetmek mevcut
          kitin üzerine yazar.
        </p>
        <div class="panel box">
          <label
            >Etkin kit<select
              value={kitIdx}
              onchange={(e) => {
                kitIdx = +e.currentTarget.value;
                kitText = kits[kitIdx];
                void work("Kaydediliyor", persist);
              }}
              >{#each kits as k, i}<option value={i}>{parse(k).name}</option
                >{/each}</select
            ></label
          >
          <label
            >YAML veya JSON<textarea
              class="editor"
              spellcheck="false"
              bind:value={kitText}
            ></textarea></label
          >
          <button
            onclick={() =>
              work("Dönüştürülüyor", async () => {
                kitText = JSON.stringify(validateKit(parse(kitText)), null, 2);
              })}>JSON biçimine dönüştür</button
          >
          <p>
            Bu sürümde kurallar, uygulama rolü, analiz ve dosya izinleri ile
            tahmini token sınırı kullanılır. Harici komutlar çalıştırılmaz.
          </p>
        </div>
      {:else if page === "Sağlayıcılar"}
        <div class="title">
          <h1>Sağlayıcılar</h1>
          <button disabled={!!busy} onclick={() => work("Taranıyor", probe)}
            ><RefreshCw size={16} />CLI tara</button
          >
        </div>
        <p>
          Uygulama bilgisayarındaki komut satırı araçlarını kullanır. Oturumunu
          terminalden yönet.
        </p>
        {#each Object.entries(label) as [id, name]}
          <div class="panel box">
            <div class="between">
              <h3>{name}</h3>
              <span class="pill"
                >{providers[id] ? "Algılandı" : "Bulunamadı"}</span
              >
            </div>
            <p>{providers[id] || id + " · PATH üzerinde aranır"}</p>
            {#if !providers[id] && desktop}<button
                class="primary"
                disabled={!!busy}
                onclick={() => {
                  installId = id;
                  modal = "CLI yükle";
                }}><Plus size={15} />Yükle</button
              >{/if}
            {#if id === "agy"}<small
                >Deneysel · Plan modu ve CLI korumalı ortamı gerekir.</small
              >{/if}
          </div>{/each}
      {:else}
        <h1>Ayarlar</h1>
        <p>Bağlantılar ve bu cihazdaki kayıtlar.</p>
        {#if desktop}
          <div class="panel box">
            <div class="between">
              <h3>AgentMR · v{version}</h3>
              <button
                disabled={checking || !!busy}
                onclick={() => checkUpdates()}
                ><RefreshCw size={14} />Güncellemeleri denetle</button
              >
            </div>
            <p>{updateInfo}</p>
            {#if available}<button
                disabled={checking || !!busy}
                class="primary"
                onclick={() => work("Güncelleniyor", installUpdate)}
                >Güncelle ve yeniden başlat</button
              >{/if}
            <label
              ><input
                type="checkbox"
                style="display:inline;width:auto"
                checked={autoUpdate}
                onchange={(e) => {
                  autoUpdate = e.currentTarget.checked;
                  void work("Kaydediliyor", persist);
                }}
              /> Başlangıçta imzalı güncellemeleri otomatik yükle</label
            >
            <small
              >Her açılışta GitHub kontrol edilir. Otomatik yükleme açıksa yeni
              sürüm kurulduğunda uygulama yeniden başlar.</small
            >
          </div>
          <div class="panel box">
            <div class="between">
              <h3>MesAI bağlantıları</h3>
              <button
                disabled={!!busy}
                onclick={() =>
                  work("Yenileniyor", async () => {
                    await refreshShare();
                    await sync();
                  })}>Yenile</button
              >
            </div>
            <p>
              {shareError ||
                (!linkedJira && !linkedGit
                  ? "MesAI’de “GitLab ve Jira erişimini paylaş” seçeneğini aç."
                  : "Paylaşım MesAI üzerinden yönetilir. Yerel hesaplar korunur.")}
            </p>
            {#if linkedGit}<p>
                GitLab · {linkedGit.user} · {linkedGit.host}
              </p>{/if}
            {#if linkedJira}<p>
                Jira · {linkedJira.user} · {linkedJira.host}
              </p>{/if}
          </div>
        {/if}
        <div class="panel box">
          <h3>Git hesapları</h3>
          {#each accounts as a, i}<div class="between">
              <p>{a.user} · {a.host}</p>
              {#if a.mesai}<span class="pill">MesAI</span>{:else}
                <button
                  disabled={!!busy}
                  onclick={() =>
                    work("Kaldırılıyor", async () => {
                      await invoke("forget", a);
                      accounts = accounts.filter((x) => x !== a);
                      account = 0;
                      rows = [];
                      await persist();
                      await sync();
                    })}>Bağlantıyı kaldır</button
                >{/if}
            </div>{/each}
          <button onclick={() => (modal = "Hesap bağla")}
            ><Plus size={15} />Hesap bağla</button
          >
        </div>
        <div class="panel box">
          <h3>Yerel işlemler</h3>
          <p>
            Her dosya değişikliğini sen onaylarsın. Push ve uzaktan erişim
            kapalıdır.
          </p>
          <label
            ><input
              type="checkbox"
              style="display:inline;width:auto"
              checked={autoCommit}
              onchange={(e) => {
                autoCommit = e.currentTarget.checked;
                void work("Kaydediliyor", persist);
              }}
            /> Onaylanan düzeltmeyi otomatik commit et</label
          >
          <button onclick={() => (modal = "Geçmişi temizle")}
            ><Trash2 size={14} />Görev geçmişini temizle</button
          >
        </div>
      {/if}
    </section>
  </main>
</div>
{#if modal}
  <div class="shade">
    <div
      class="dialog panel"
      role="dialog"
      aria-modal="true"
      aria-label={modal}
    >
      <div class="between">
        <h2>{modal}</h2>
        <button class="icon" disabled={!!busy} onclick={close}
          ><X size={18} /></button
        >
      </div>
      {#if modal === "Hesap bağla"}
        <p>
          GitHub veya GitLab hesabındaki açık incelemeleri getir. Token,
          başarılı bağlantıdan sonra Windows kimlik bilgileri kasasında tutulur.
        </p>
        {#if !desktop}<div class="banner">
            Hesap eklemek için masaüstü uygulamasını kullan.
          </div>{/if}
        <div class="actions">
          {#each ["https://gitlab.com", "https://github.com", ""] as v}<button
              class={["toggle", { chosen: host === v }]}
              onclick={() => {
                host = v;
                token = "";
              }}
              >{v.includes("github")
                ? "GitHub"
                : v
                  ? "GitLab.com"
                  : "Şirket GitLab"}</button
            >{/each}
        </div>
        <label
          >Sunucu adresi<input
            type="url"
            bind:value={host}
            oninput={() => (token = "")}
            placeholder="https://gitlab.example.com"
          /></label
        >
        <label
          >Hesap etiketi<input
            bind:value={user}
            placeholder="İş hesabım"
          /></label
        >
        <label
          >Kişisel erişim tokenı<input
            type="password"
            autocomplete="off"
            bind:value={token}
            disabled={!desktop}
          /></label
        >
        <button
          class="primary"
          disabled={!!busy || !desktop}
          onclick={() => work("Bağlanıyor", connect)}>Hesabı bağla</button
        >
      {:else if modal === "CLI yükle"}
        <p>
          {label[installId]} bu bilgisayara Windows Paket Yöneticisi aracılığıyla
          yüklenecek.
        </p>
        <pre>{cliPackages[installId]} · winget</pre>
        <p>
          Yükle seçeneğiyle WinGet kaynak ve paket koşullarını kabul edersin.
          Kurulumdan sonra CLI’ın kendi oturumunu açman gerekir.
        </p>
        <button
          class="primary"
          disabled={!!busy}
          onclick={() => work("Kuruluyor", installCli)}>Yükle</button
        >
      {:else if modal === "Jira Cloud"}
        {#if linkedJira}
          <p>MesAI · {linkedJira.host} · {linkedJira.user}</p>
          <label
            >Kart anahtarı<input
              bind:value={key}
              placeholder="PAY-123"
            /></label
          >
          <button
            disabled={!!busy || !key}
            class="primary"
            onclick={() =>
              work("Okunuyor", async () => {
                jira = await api(linkedJira, "jira", "", {}, key);
                close();
              })}>MesAI hesabıyla oku</button
          >
          <hr />
        {/if}
        <p>
          Kişisel REST isteği. Bilgiler yalnızca bu istek için kullanılır. Alan
          bazında kısıtlanmış tokenlar desteklenmez.
        </p>
        <label
          >Jira adresi<input
            bind:value={site}
            placeholder="https://sirket.atlassian.net"
            oninput={() => (jt = "")}
          /></label
        ><label>Kart<input bind:value={key} /></label><label
          >E-posta<input bind:value={email} /></label
        ><label>Token<input type="password" bind:value={jt} /></label>
        <button
          class="primary"
          disabled={!!busy || !jt}
          onclick={() =>
            work("Okunuyor", async () => {
              jira = await api(
                { host: site, user: email },
                "jira",
                jt,
                {},
                key,
              );
              close();
            })}>Kartı oku</button
        >
      {:else if modal === "Geçmişi temizle"}
        <p>Bu cihazda saklanan tüm görev kayıtları silinecek.</p>
        <button
          onclick={() =>
            work("Temizleniyor", async () => {
              tasks = [];
              await persist();
              close();
            })}>Geçmişi sil</button
        >
      {:else if modal === "Görev hazırla"}
        <p>{selected.title} · {kit.name}</p>
        {#if !demo}
          {#if edit}<label
              >Yerel depo kökü<input
                placeholder="C:\Projects\payments"
                bind:value={root}
                oninput={() => (old = "")}
              /></label
            >
            <label
              >Dosya yolu<input
                bind:value={file}
                oninput={() => (old = "")}
              /></label
            >
            <button
              disabled={!!busy}
              onclick={() => work("Doğrulanıyor", readFile)}
              >Dosyayı doğrula</button
            >
            {#if old}<details>
                <summary>Gönderilecek kaynak · {old.length} karakter</summary>
                <pre>{old}</pre>
              </details>{/if}
          {/if}
          <label
            >Sağlayıcı<select bind:value={agent}
              ><option value=""
                >Otomatik · {label[chosen] || "Uygun ajan yok"}</option
              >{#each candidates as a}<option
                  value={a.id}
                  disabled={!!a.blocked}
                  >{label[a.id]} · {a.blocked ||
                    "~" + a.total + " token"}</option
                >{/each}</select
            ></label
          >
          <label
            >Ek talimat<textarea rows="2" bind:value={cmd}></textarea></label
          >
          {#if docs.length}
            <details open>
              <summary
                >Kit belgeleri · {picks.length} / {docs.length} seçili</summary
              >
              <p>
                Yalnızca işaretli belgeler CLI'a gönderilir. İş akışı önermek
                için ek talimata /komut yaz.
              </p>
              <div class="between">
                <button onclick={recommend}>Yeniden öner</button>
                <button onclick={() => (picks = [])}>Seçimi temizle</button>
              </div>
              <input
                aria-label="Kit belgesi ara"
                placeholder="Ad veya tür ara"
                bind:value={searchDoc}
              />
              <div style="max-height:180px;overflow:auto">
                {#each docs as doc, i}
                  {#if (doc.kind + "/" + doc.name)
                    .toLowerCase()
                    .includes(searchDoc.toLowerCase())}
                    <label
                      style="display:flex;flex-direction:row;align-items:center;gap:8px"
                    >
                      <input
                        style="width:auto"
                        type="checkbox"
                        value={i}
                        checked={picks.includes(i)}
                        onchange={(e) =>
                          (picks = e.currentTarget.checked
                            ? [...picks, i]
                            : picks.filter((x) => x !== i))}
                      />
                      {doc.kind}/{doc.name} · ~{Math.ceil(doc.text.length / 3)} token
                    </label>
                  {/if}
                {/each}
              </div>
            </details>
          {/if}
          {#if contextSize > 48000}<p>
              48 KB sınırı aşıldı. Daha az belge seçin veya bağlamı kısaltın.
            </p>{/if}
          <details>
            <summary>Gönderilecek bağlam</summary>
            <pre>{context}</pre>
          </details>
          <p>
            Bu içerik seçili CLI üzerinden sağlayıcıya iletilebilir. Hassas
            verileri kontrol et. Tahmini giriş ve çıktı toplamı {estimate} token.
            Kit sınırı {kit.limits.tokens} token. Gerçek tüketim farklı olabilir.
          </p>
        {:else}<div class="banner">
            Örnek veri · CLI çalışmaz, dosyalar değişmez.
          </div>
          <p>{active.body}</p>{/if}
        <button
          class="primary"
          disabled={!!busy ||
            (!demo && (contextSize > 48000 || !chosen || (edit && !old)))}
          onclick={() => work("Ajan çalışıyor", start)}
          ><Sparkles size={15} />{demo
            ? "Örneği görüntüle"
            : "Onayla ve çalıştır"}</button
        >
      {:else if draft}
        <p>{draft.summary}</p>
        {#if draft.before}<pre class="minus">− {draft.before}</pre>
          <pre class="plus">+ {draft.after}</pre>{/if}
        {#if !demo}
          {#each reviews as review}
            <hr />
            <b
              >{label[review.agent]} · {review.role} · {review.tokens ?? "—"} token</b
            >
            <p>{review.summary}</p>
          {/each}
          <details>
            <summary
              >Alt görev ver · {Math.max(0, kit.limits.tokens - used)} token kaldı</summary
            >
            <label
              >Rol<select disabled={!!busy} bind:value={mode}
                ><option value="review">Kod inceleme</option><option
                  value="test">Test önerisi</option
                ></select
              ></label
            >
            <p>
              Özet, yorum ve fark yeni CLI oturumuna gönderilir. Tahmin, bu
              aktarımı ve geçmiş denemeleri içerir.
            </p>
            {#each ranked as r}<p>
                {label[r.id]} · {r.blocked || "~" + r.total + " token"}
                {r.id === lead ? "· İlk ajan" : ""}
              </p>{/each}
            {#if depth >= kit.limits.depth}<p>Devir sınırına ulaşıldı.</p>
            {:else if viable.length}
              <div class="actions">
                <button
                  disabled={!!busy}
                  onclick={() => work("İnceleniyor", () => delegate(false))}
                  >{label[viable[0].id]} ile çalıştır</button
                >
                {#if viable.length > 1 && kit.limits.parallel > 1}<button
                    disabled={!!busy}
                    onclick={() =>
                      work("Paralel inceleme", () => delegate(true))}
                    >Paralel çalıştır</button
                  >{/if}
              </div>
            {:else}<p>Bu rol için uygun ajan yok.</p>{/if}
          </details>
        {/if}
        {#if !demo && edit && draft.before && draft.new !== old}
          <p>
            {file} dosyasına uygulanacak. Testler çalıştırılmadı. {commitEnabled
              ? "Yalnız bu dosya için yerel commit oluşturulacak."
              : "Commit oluşturulmayacak."}
          </p>
          <button
            class="primary"
            disabled={!!busy}
            onclick={() => work("Uygulanıyor", apply)}
            >{commitEnabled ? "Uygula ve commit et" : "Dosyaya uygula"}</button
          >{:else}<button disabled={!!busy} onclick={close}>Kapat</button>{/if}
      {/if}
      {#if error}<div class="banner bad">{error}</div>{/if}{#if busy}<p>
          {busy}…
        </p>{/if}
    </div>
  </div>{/if}
