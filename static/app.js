/* Rush — browser shell logic (vanilla, no build step) */

const ENGINES = {
  bing: (q) => `https://www.bing.com/search?q=${encodeURIComponent(q)}`,
  duckduckgo: (q) => `https://duckduckgo.com/?q=${encodeURIComponent(q)}`,
  google: (q) => `https://www.google.com/search?q=${encodeURIComponent(q)}`,
  wikipedia: (q) => `https://id.wikipedia.org/w/index.php?search=${encodeURIComponent(q)}`,
};

const QUICK_LINKS = [
  { url: "https://id.wikipedia.org/wiki/Halaman_Utama", host: "id.wikipedia.org", label: "Ensiklopedia", mark: "W" },
  { url: "https://news.ycombinator.com/", host: "news.ycombinator.com", label: "Berita teknologi", mark: "Y" },
  { url: "https://github.com/", host: "github.com", label: "Kode sumber", mark: "G" },
  { url: "https://www.rust-lang.org/", host: "rust-lang.org", label: "Bahasa Rust", mark: "R" },
  { url: "https://developer.mozilla.org/", host: "developer.mozilla.org", label: "Dokumentasi web", mark: "M" },
  { url: "https://www.bing.com/", host: "bing.com", label: "Mesin pencari", mark: "B" },
  { url: "https://archive.org/", host: "archive.org", label: "Arsip internet", mark: "A" },
  { url: "https://example.com/", host: "example.com", label: "Halaman uji", mark: "E" },
];

const STORAGE_KEY = "rush.settings.v1";

const state = {
  tabs: [],
  activeId: null,
  seq: 0,
  history: [],
  bookmarks: [],
  settings: { theme: "paper", engine: "bing" },
  closed: [],
  palette: { open: false, items: [], index: 0 },
  lastRecorded: null,
  noticeDismissed: false,
};

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));

const el = {
  frameNotice: document.getElementById("frameNotice"),
  openDirect: document.getElementById("openDirect"),
  dismissNotice: document.getElementById("dismissNotice"),
  tabs: $("#tabs"),
  views: $("#views"),
  omnibox: $("#omnibox"),
  omniboxForm: $("#omniboxForm"),
  omniboxBadge: $("#omniboxBadge"),
  back: $("#backBtn"),
  fwd: $("#fwdBtn"),
  reload: $("#reloadBtn"),
  star: $("#starBtn"),
  panelBtn: $("#panelBtn"),
  themeBtn: $("#themeBtn"),
  panel: $("#panel"),
  scrim: $("#scrim"),
  progress: $("#progress"),
  bar: $("#progress span"),
  bookmarksBar: $("#bookmarksBar"),
  historyList: $("#historyList"),
  bookmarkList: $("#bookmarkList"),
  historySearch: $("#historySearch"),
  palette: $("#palette"),
  paletteInput: $("#paletteInput"),
  paletteList: $("#paletteList"),
  toasts: $("#toasts"),
  themeSelect: $("#themeSelect"),
  engineSelect: $("#engineSelect"),
  healthLine: $("#healthLine"),
  bookmarkCount: $("#bookmarkCount"),
};

/* ── helpers ─────────────────────────────────────────────────────────── */

function hostOf(url) {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

function originOf(url) {
  try {
    return new URL(url).origin;
  } catch {
    return "";
  }
}

function timeAgo(ts) {
  const diff = Math.max(0, Date.now() - ts);
  const min = Math.floor(diff / 60000);
  if (min < 1) return "baru saja";
  if (min < 60) return `${min} mnt lalu`;
  const hrs = Math.floor(min / 60);
  if (hrs < 24) return `${hrs} jam lalu`;
  const days = Math.floor(hrs / 24);
  if (days < 30) return `${days} hari lalu`;
  return new Date(ts).toLocaleDateString("id-ID", { day: "numeric", month: "short" });
}

function normalizeUrl(input) {
  const raw = String(input || "").trim();
  if (!raw) return null;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(raw)) return raw;
  if (/^(mailto|tel|magnet|ftp):/i.test(raw)) return raw;
  const looksLikeHost = /^[^\s/?#]+\.[^\s/?#]{2,}([/?#].*)?$/.test(raw);
  if (looksLikeHost) return `https://${raw}`;
  return ENGINES[state.settings.engine](raw);
}

const MODE = window.RUSH_MODE === "static" ? "static" : "server";

function faviconUrl(url) {
  if (!url) return null;
  if (MODE === "static") {
    const host = hostOf(url);
    return host ? `https://icons.duckduckgo.com/ip3/${host}.ico` : null;
  }
  return `/api/favicon?url=${encodeURIComponent(url)}`;
}

function toast(message) {
  const node = document.createElement("div");
  node.className = "toast";
  node.textContent = message;
  el.toasts.appendChild(node);
  setTimeout(() => {
    node.classList.add("is-out");
    setTimeout(() => node.remove(), 220);
  }, 2400);
}

function icon(id, cls = "ic") {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", cls);
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#${id}`);
  svg.appendChild(use);
  return svg;
}

/* ── api ─────────────────────────────────────────────────────────────── */

const STATIC_KEYS = { history: "rush.history", bookmarks: "rush.bookmarks" };

function readLocal(key) {
  try {
    const parsed = JSON.parse(localStorage.getItem(key) || "[]");
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function writeLocal(key, items) {
  try {
    localStorage.setItem(key, JSON.stringify(items));
  } catch {
    /* kuota penuh — abaikan */
  }
}

function staticEntry(url, title) {
  return { id: Date.now() + Math.floor(Math.random() * 1000), url, title, host: hostOf(url), ts: Date.now() };
}

const staticApi = {
  async getHistory() {
    return readLocal(STATIC_KEYS.history);
  },
  async getBookmarks() {
    return readLocal(STATIC_KEYS.bookmarks);
  },
  async addHistory(url, title) {
    const items = readLocal(STATIC_KEYS.history).filter((entry) => entry.url !== url);
    items.unshift(staticEntry(url, title));
    const trimmed = items.slice(0, 400);
    writeLocal(STATIC_KEYS.history, trimmed);
    state.history = trimmed;
  },
  async removeHistory(id) {
    const items = readLocal(STATIC_KEYS.history).filter((entry) => entry.id !== id);
    writeLocal(STATIC_KEYS.history, items);
    state.history = items;
  },
  async clearHistory() {
    writeLocal(STATIC_KEYS.history, []);
    state.history = [];
  },
  async addBookmark(url, title) {
    const items = readLocal(STATIC_KEYS.bookmarks).filter((entry) => entry.url !== url);
    items.unshift(staticEntry(url, title));
    writeLocal(STATIC_KEYS.bookmarks, items);
    state.bookmarks = items;
    return true;
  },
  async removeBookmark(id) {
    const items = readLocal(STATIC_KEYS.bookmarks).filter((entry) => entry.id !== id);
    writeLocal(STATIC_KEYS.bookmarks, items);
    state.bookmarks = items;
  },
};

const serverApi = {
  async getHistory() {
    const res = await fetch("/api/history");
    return res.ok ? res.json() : [];
  },
  async getBookmarks() {
    const res = await fetch("/api/bookmarks");
    return res.ok ? res.json() : [];
  },
  async addHistory(url, title) {
    await fetch("/api/history", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, title }),
    });
    state.history = await serverApi.getHistory();
  },
  async removeHistory(id) {
    await fetch(`/api/history/${id}`, { method: "DELETE" });
    state.history = state.history.filter((entry) => entry.id !== id);
  },
  async clearHistory() {
    await fetch("/api/history", { method: "DELETE" });
    state.history = [];
  },
  async addBookmark(url, title) {
    const res = await fetch("/api/bookmarks", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, title }),
    });
    state.bookmarks = await serverApi.getBookmarks();
    return res.ok;
  },
  async removeBookmark(id) {
    await fetch(`/api/bookmarks/${id}`, { method: "DELETE" });
    state.bookmarks = state.bookmarks.filter((entry) => entry.id !== id);
  },
};

const api = MODE === "static" ? staticApi : serverApi;

/* ── settings & theme ────────────────────────────────────────────────── */

function loadSettings() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}");
    state.settings = { ...state.settings, ...saved };
  } catch {
    /* ignore corrupt settings */
  }
  el.themeSelect.value = state.settings.theme;
  el.engineSelect.value = state.settings.engine;
  applyTheme(state.settings.theme);
}

function saveSettings() {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(state.settings));
}

function applyTheme(pref) {
  const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const theme = pref === "auto" ? (systemDark ? "ink" : "paper") : pref;
  document.documentElement.dataset.theme = theme;
}

function toggleTheme() {
  state.settings.theme = document.documentElement.dataset.theme === "ink" ? "paper" : "ink";
  el.themeSelect.value = state.settings.theme;
  applyTheme(state.settings.theme);
  saveSettings();
  refreshStartPages();
}

/* ── tabs ────────────────────────────────────────────────────────────── */

function activeTab() {
  return state.tabs.find((tab) => tab.id === state.activeId) || null;
}

function createTab(options = {}) {
  const tab = {
    id: ++state.seq,
    url: "",
    title: "Tab baru",
    favicon: null,
    stack: [],
    index: -1,
    loading: false,
    view: document.createElement("div"),
  };
  tab.view.className = "view";
  el.views.appendChild(tab.view);
  state.tabs.push(tab);
  renderStartPage(tab);
  setActive(tab.id, { focus: options.focus !== false });
  if (options.url) navigate(tab, options.url);
  return tab;
}

function closeTab(id) {
  const index = state.tabs.findIndex((tab) => tab.id === id);
  if (index === -1) return;
  const tab = state.tabs[index];
  if (tab.url) state.closed.push({ url: tab.url, title: tab.title });
  tab.view.remove();
  state.tabs.splice(index, 1);
  if (state.activeId === id) {
    const next = state.tabs[index] || state.tabs[index - 1];
    if (next) setActive(next.id, { focus: false });
    else createTab({ focus: false });
  }
  renderTabs();
}

function reopenTab() {
  const last = state.closed.pop();
  if (!last) {
    toast("Tidak ada tab yang bisa dibuka ulang");
    return;
  }
  createTab({ url: last.url });
}

function setActive(id, options = {}) {
  state.activeId = id;
  for (const tab of state.tabs) tab.view.hidden = tab.id !== id;
  const tab = activeTab();
  renderTabs();
  syncOmnibox();
  updateNavButtons();
  updateStar();
  if (options.focus) el.omnibox.focus();
}

function renderTabs() {
  el.tabs.textContent = "";
  state.tabs.forEach((tab, i) => {
    const node = document.createElement("div");
    node.className = `tab${tab.id === state.activeId ? " is-active" : ""}${tab.loading ? " is-loading" : ""}`;
    node.setAttribute("role", "tab");
    node.setAttribute("aria-selected", String(tab.id === state.activeId));
    node.title = tab.url || "Tab baru";

    const idx = document.createElement("span");
    idx.className = "tab-index";
    idx.textContent = String(i + 1).padStart(2, "0");

    const fav = document.createElement(tab.favicon ? "img" : "span");
    fav.className = "tab-favicon" + (tab.favicon ? "" : " is-empty");
    if (tab.favicon) {
      fav.src = tab.favicon;
      fav.alt = "";
      fav.addEventListener("error", () => fav.classList.add("is-empty"));
    }

    const title = document.createElement("span");
    title.className = "tab-title";
    title.textContent = tab.title || hostOf(tab.url) || "Tab baru";

    const close = document.createElement("button");
    close.className = "tab-close";
    close.setAttribute("aria-label", "Tutup tab");
    close.appendChild(icon("i-close"));
    close.addEventListener("click", (ev) => {
      ev.stopPropagation();
      closeTab(tab.id);
    });

    node.append(idx, fav, title, close);
    node.addEventListener("click", () => setActive(tab.id, { focus: false }));
    node.addEventListener("auxclick", (ev) => {
      if (ev.button === 1) closeTab(tab.id);
    });
    el.tabs.appendChild(node);
    if (tab.id === state.activeId) node.scrollIntoView({ block: "nearest", inline: "nearest" });
  });

  const current = activeTab();
  document.title = current && current.title ? `${current.title} · Rush` : "Rush";
}

function updateNavButtons() {
  const tab = activeTab();
  el.back.disabled = !tab || tab.index <= -1;
  el.fwd.disabled = !tab || tab.index >= tab.stack.length - 1;
}

/* ── navigation ──────────────────────────────────────────────────────── */

function startProgress() {
  el.progress.classList.add("is-active");
  el.progress.classList.remove("is-done");
  el.bar.style.width = "12%";
  setTimeout(() => {
    if (el.progress.classList.contains("is-active")) el.bar.style.width = "62%";
  }, 140);
  setTimeout(() => {
    if (el.progress.classList.contains("is-active")) el.bar.style.width = "84%";
  }, 1100);
}

function finishProgress() {
  if (!el.progress.classList.contains("is-active")) return;
  el.progress.classList.add("is-done");
  setTimeout(() => {
    el.progress.classList.remove("is-active", "is-done");
    el.bar.style.width = "0%";
  }, 280);
}

function showStartPage(tab) {
  const view = tab.view;
  const iframe = view.querySelector("iframe");
  if (iframe) iframe.hidden = true;
  const start = view.querySelector(".start");
  if (start) start.hidden = false;
  tab.url = "";
  tab.title = "Tab baru";
  tab.favicon = null;
  updateFrameNotice(null);
  renderTabs();
  syncOmnibox();
  updateNavButtons();
  updateStar();
}

function ensureIframe(tab) {
  let iframe = tab.view.querySelector("iframe");
  if (!iframe) {
    iframe = document.createElement("iframe");
    iframe.setAttribute("title", "Konten halaman");
    iframe.setAttribute("referrerpolicy", "no-referrer");
    iframe.addEventListener("load", () => onFrameLoad(tab));
    iframe.addEventListener("error", () => {
      tab.loading = false;
      finishProgress();
      renderTabs();
      toast("Halaman gagal dimuat");
    });
    tab.view.appendChild(iframe);
  }
  iframe.hidden = false;
  const start = tab.view.querySelector(".start");
  if (start) start.hidden = true;
  return iframe;
}

function navigate(tab, rawUrl, options = {}) {
  const url = normalizeUrl(rawUrl);
  if (!url) return;
  if (/^(mailto|tel|magnet|ftp):/i.test(url)) {
    toast(`Tautan eksternal: ${url}`);
    return;
  }
  if (!/^https?:\/\//i.test(url)) {
    toast("Hanya alamat http dan https yang didukung");
    return;
  }

  tab.url = url;
  tab.title = hostOf(url);
  tab.favicon = null;
  tab.loading = true;
  tab.loadStartedAt = Date.now();

  if (options.push !== false) {
    tab.stack = tab.stack.slice(0, tab.index + 1);
    tab.stack.push(url);
    tab.index = tab.stack.length - 1;
  }

  const iframe = ensureIframe(tab);
  iframe.src =
    MODE === "static"
      ? url
      : `/api/page?url=${encodeURIComponent(url)}&theme=${document.documentElement.dataset.theme}`;

  startProgress();
  renderTabs();
  syncOmnibox();
  updateNavButtons();
  updateStar();
}

function updateFrameNotice(tab) {
  if (MODE !== "static" || !el.frameNotice) return;
  const visible = Boolean(tab && tab.url) && !state.noticeDismissed;
  el.frameNotice.hidden = !visible;
  if (visible) el.frameNotice.dataset.url = tab.url;
}

function onFrameLoad(tab) {
  tab.loading = false;
  finishProgress();
  updateFrameNotice(tab);
  const iframe = tab.view.querySelector("iframe");
  try {
    const doc = iframe.contentDocument;
    const baseMeta = doc && doc.querySelector('meta[name="rush-base"]');
    if (!baseMeta && MODE !== "static") return;
    if (doc) {
      if (baseMeta && baseMeta.content && baseMeta.content !== tab.url) {
        tab.url = baseMeta.content;
        if (tab.index >= 0) tab.stack[tab.index] = baseMeta.content;
      }
      const title = (doc.title || "").trim();
      if (title) tab.title = title;
      const link = doc.querySelector('link[rel~="icon"], link[rel="shortcut icon"]');
      let iconHref = null;
      if (link) {
        try {
          iconHref = new URL(link.getAttribute("href"), doc.baseURI).href;
        } catch {
          iconHref = null;
        }
      }
      tab.favicon = faviconUrl(iconHref || tab.url);
    }
  } catch {
    /* cross-origin frame: keep the host name as the title */
  }
  renderTabs();
  syncOmnibox();
  updateNavButtons();
  updateStar();
  recordVisit(tab);
}

function recordVisit(tab) {
  if (!tab.url || state.lastRecorded === tab.url) return;
  state.lastRecorded = tab.url;
  api
    .addHistory(tab.url, tab.title)
    .then(() => {
      renderHistoryPanel();
      refreshStartPages();
    })
    .catch(() => {});
}

function goBack() {
  const tab = activeTab();
  if (!tab) return;
  if (tab.index <= 0) {
    tab.index = -1;
    showStartPage(tab);
    return;
  }
  tab.index -= 1;
  navigate(tab, tab.stack[tab.index], { push: false });
}

function goForward() {
  const tab = activeTab();
  if (!tab || tab.index >= tab.stack.length - 1) return;
  tab.index += 1;
  navigate(tab, tab.stack[tab.index], { push: false });
}

function reload() {
  const tab = activeTab();
  if (!tab || !tab.url) return;
  navigate(tab, tab.url, { push: false });
}

/* ── omnibox ─────────────────────────────────────────────────────────── */

function syncOmnibox() {
  const tab = activeTab();
  if (document.activeElement === el.omnibox) return;
  el.omnibox.value = tab && tab.url ? tab.url : "";
  updateOmniboxBadge(tab);
}

function updateOmniboxBadge(tab) {
  const url = tab && tab.url ? tab.url : "";
  const id = !url ? "i-search" : url.startsWith("https://") ? "i-lock" : "i-globe";
  el.omniboxBadge.textContent = "";
  el.omniboxBadge.appendChild(icon(id));
}

function updateStar() {
  const tab = activeTab();
  const saved = tab && tab.url && state.bookmarks.some((bm) => bm.url === tab.url);
  el.star.textContent = "";
  el.star.appendChild(icon(saved ? "i-star-fill" : "i-star"));
  el.star.classList.toggle("is-on", Boolean(saved));
  el.star.title = saved ? "Hapus markah" : "Markahi halaman ini";
}

function submitOmnibox() {
  const value = el.omnibox.value.trim();
  if (!value) return;
  const tab = activeTab() || createTab({ focus: false });
  el.omnibox.blur();
  navigate(tab, value);
}

async function toggleBookmark() {
  const tab = activeTab();
  if (!tab || !tab.url) {
    toast("Buka halaman dulu untuk menandainya");
    return;
  }
  const existing = state.bookmarks.find((bm) => bm.url === tab.url);
  if (existing) {
    await api.removeBookmark(existing.id);
    toast("Markah dihapus");
  } else {
    await api.addBookmark(tab.url, tab.title);
    toast("Halaman ditandai");
  }
  renderBookmarkBar();
  renderBookmarkPanel();
  updateStar();
  refreshStartPages();
}

/* ── start page ──────────────────────────────────────────────────────── */

function renderStartPage(tab) {
  const tpl = document.getElementById("tpl-start");
  const node = tpl.content.firstElementChild.cloneNode(true);
  tab.view.appendChild(node);

  node.querySelector('[data-role="start-search"]').addEventListener("submit", (ev) => {
    ev.preventDefault();
    const input = ev.currentTarget.querySelector("input");
    const value = input.value.trim();
    if (!value) return;
    navigate(tab, value);
  });

  const tiles = node.querySelector('[data-role="tiles"]');
  QUICK_LINKS.forEach((link, i) => {
    const tile = document.createElement("button");
    tile.className = "tile";
    tile.style.animationDelay = `${90 + i * 40}ms`;
    tile.innerHTML = `<span class="tile-mark">${link.mark}</span>
      <span class="tile-host">${link.host}</span>
      <span class="tile-label">${link.label}</span>`;
    tile.addEventListener("click", () => navigate(tab, link.url));
    tiles.appendChild(tile);
  });

  refreshStartPage(node, tab);
  updateClocks();
}

function refreshStartPage(node, tab) {
  const recent = node.querySelector('[data-role="recent"]');
  const stats = node.querySelector('[data-role="stats"]');
  const items = state.history.slice(0, 6);
  recent.textContent = "";

  if (!items.length) {
    const empty = document.createElement("div");
    empty.className = "recent-empty";
    empty.textContent = "Belum ada riwayat. Coba buka salah satu jalan pintas di atas.";
    recent.appendChild(empty);
  } else {
    items.forEach((entry, i) => {
      const row = document.createElement("button");
      row.className = "recent-row";
      row.style.animationDelay = `${120 + i * 45}ms`;
      row.innerHTML = `<span class="recent-idx">${String(i + 1).padStart(2, "0")}</span>
        <span class="recent-title">${escapeHtml(entry.title || entry.host || entry.url)}</span>
        <span class="recent-host">${escapeHtml(entry.host || hostOf(entry.url))}</span>
        <span class="recent-time">${timeAgo(entry.ts)}</span>`;
      row.addEventListener("click", () => navigate(tab, entry.url));
      recent.appendChild(row);
    });
  }

  const visits = state.history.length;
  const marks = state.bookmarks.length;
  stats.innerHTML = `<span><b>${visits}</b> kunjungan tersimpan</span>
    <span><b>${marks}</b> markah</span>
    <span>mesin <b>rust</b></span>`;

  const set = (role, value) => {
    const target = node.querySelector(`[data-role="${role}"]`);
    if (target) target.textContent = value;
  };
  const themeLabel = state.settings.theme === "ink" ? "tinta" : state.settings.theme === "auto" ? "auto" : "kertas";
  set("card-theme", themeLabel);
  set("card-engine", state.settings.engine);
  set("card-tabs", String(state.tabs.length));
  set("card-marks", String(marks));
  set("card-no", String(state.tabs.indexOf(tab) + 1).padStart(2, "0"));
}

function refreshStartPages() {
  for (const tab of state.tabs) {
    const start = tab.view.querySelector(".start");
    if (start) refreshStartPage(start, tab);
  }
}

function escapeHtml(text) {
  return String(text).replace(/[&<>"']/g, (ch) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[ch]);
}

function updateClocks() {
  const now = new Date();
  const time = now.toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit" });
  const date = now.toLocaleDateString("id-ID", { weekday: "long", day: "numeric", month: "long" });
  for (const node of $$('[data-role="clock-time"]')) node.textContent = time;
  for (const node of $$('[data-role="clock-date"]')) node.textContent = date;
}

/* ── bookmarks bar & panels ──────────────────────────────────────────── */

function renderBookmarkBar() {
  el.bookmarksBar.textContent = "";
  for (const bm of state.bookmarks.slice(0, 24)) {
    const chip = document.createElement("button");
    chip.className = "bm-chip";
    chip.title = bm.url;
    const img = document.createElement("img");
    img.src = faviconUrl(bm.url);
    img.alt = "";
    img.addEventListener("error", () => img.replaceWith(Object.assign(document.createElement("span"), { className: "mono-dot" })));
    const label = document.createElement("span");
    label.textContent = bm.title || bm.host || hostOf(bm.url);
    chip.append(img, label);
    chip.addEventListener("click", () => {
      const tab = activeTab() || createTab({ focus: false });
      navigate(tab, bm.url);
    });
    el.bookmarksBar.appendChild(chip);
  }
}

function renderHistoryPanel() {
  const query = el.historySearch.value.trim().toLowerCase();
  const items = state.history.filter(
    (entry) => !query || `${entry.title} ${entry.host} ${entry.url}`.toLowerCase().includes(query),
  );
  el.historyList.textContent = "";
  if (!items.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = query ? "Tidak ada riwayat yang cocok." : "Riwayat masih kosong.";
    el.historyList.appendChild(empty);
    return;
  }
  for (const entry of items) {
    el.historyList.appendChild(panelRow(entry, () => api.removeHistory(entry.id).then(renderHistoryPanel)));
  }
}

function renderBookmarkPanel() {
  el.bookmarkList.textContent = "";
  el.bookmarkCount.textContent = `${state.bookmarks.length} markah`;
  if (!state.bookmarks.length) {
    const empty = document.createElement("div");
    empty.className = "empty";
    empty.textContent = "Belum ada markah. Tekan ikon bintang di bilah alamat.";
    el.bookmarkList.appendChild(empty);
    return;
  }
  for (const entry of state.bookmarks) {
    el.bookmarkList.appendChild(
      panelRow(entry, () =>
        api.removeBookmark(entry.id).then(() => {
          renderBookmarkPanel();
          renderBookmarkBar();
          updateStar();
        }),
      ),
    );
  }
}

function panelRow(entry, onDelete) {
  const row = document.createElement("div");
  row.className = "row";
  const main = document.createElement("button");
  main.className = "row-main";
  main.innerHTML = `<span class="row-title">${escapeHtml(entry.title || entry.host || entry.url)}</span>
    <span class="row-meta">${escapeHtml(entry.host || hostOf(entry.url))} · ${timeAgo(entry.ts)}</span>`;
  main.addEventListener("click", () => {
    const tab = activeTab() || createTab({ focus: false });
    navigate(tab, entry.url);
  });
  const del = document.createElement("button");
  del.className = "row-del";
  del.setAttribute("aria-label", "Hapus");
  del.appendChild(icon("i-trash"));
  del.addEventListener("click", onDelete);
  row.append(main, del);
  return row;
}

function openPanel(tabName) {
  el.panel.classList.add("is-open");
  el.panel.setAttribute("aria-hidden", "false");
  el.scrim.hidden = false;
  el.panelBtn.classList.add("is-on");
  if (tabName) selectPanelTab(tabName);
  if (tabName === "history") renderHistoryPanel();
  if (tabName === "bookmarks") renderBookmarkPanel();
}

function closePanel() {
  el.panel.classList.remove("is-open");
  el.panel.setAttribute("aria-hidden", "true");
  el.scrim.hidden = true;
  el.panelBtn.classList.remove("is-on");
}

function togglePanel(tabName) {
  if (el.panel.classList.contains("is-open")) closePanel();
  else openPanel(tabName);
}

function selectPanelTab(name) {
  for (const tab of $$(".panel-tab")) tab.classList.toggle("is-active", tab.dataset.panel === name);
  for (const body of $$(".panel-body")) body.classList.toggle("is-active", body.dataset.panelBody === name);
}

/* ── command palette ─────────────────────────────────────────────────── */

function paletteActions() {
  return [
    { kind: "aksi", label: "Tab baru", hint: "ctrl T", run: () => createTab({}) },
    { kind: "aksi", label: "Buka ulang tab terakhir", hint: "ctrl shift T", run: reopenTab },
    { kind: "aksi", label: "Muat ulang halaman", hint: "ctrl R", run: reload },
    { kind: "aksi", label: "Fokus bilah alamat", hint: "ctrl L", run: focusOmnibox },
    { kind: "aksi", label: "Panel riwayat", hint: "ctrl B", run: () => openPanel("history") },
    { kind: "aksi", label: "Panel markah", run: () => openPanel("bookmarks") },
    { kind: "aksi", label: "Ganti tema", run: toggleTheme },
    { kind: "aksi", label: "Markahi halaman ini", run: toggleBookmark },
  ];
}

function openPalette() {
  state.palette.open = true;
  state.palette.index = 0;
  el.palette.hidden = false;
  el.paletteInput.value = "";
  renderPalette("");
  el.paletteInput.focus();
}

function closePalette() {
  state.palette.open = false;
  el.palette.hidden = true;
}

function renderPalette(query) {
  const q = query.trim().toLowerCase();
  const items = [];
  const actions = paletteActions().filter((a) => !q || a.label.toLowerCase().includes(q));
  actions.forEach((a) => items.push({ ...a, kind: "aksi" }));

  if (q) {
    state.bookmarks
      .filter((bm) => `${bm.title} ${bm.url}`.toLowerCase().includes(q))
      .slice(0, 4)
      .forEach((bm) => items.push({ kind: "markah", label: bm.title || bm.url, hint: bm.host, url: bm.url }));
    state.history
      .filter((entry) => `${entry.title} ${entry.url}`.toLowerCase().includes(q))
      .slice(0, 6)
      .forEach((entry) => items.push({ kind: "riwayat", label: entry.title || entry.url, hint: entry.host, url: entry.url }));
    items.push({ kind: "cari", label: `Cari “${query.trim()}” di ${state.settings.engine}`, url: query.trim() });
  }

  state.palette.items = items;
  state.palette.index = Math.min(state.palette.index, Math.max(0, items.length - 1));
  el.paletteList.textContent = "";

  items.forEach((item, i) => {
    const node = document.createElement("button");
    node.className = `palette-item${i === state.palette.index ? " is-active" : ""}`;
    node.setAttribute("role", "option");
    node.innerHTML = `<span class="kind">${item.kind}</span>
      <span class="label">${escapeHtml(item.label)}</span>
      <span class="hint">${escapeHtml(item.hint || "")}</span>`;
    node.addEventListener("click", () => runPaletteItem(item));
    node.addEventListener("mousemove", () => {
      if (state.palette.index !== i) {
        state.palette.index = i;
        $$(".palette-item", el.paletteList).forEach((n, idx) => n.classList.toggle("is-active", idx === i));
      }
    });
    el.paletteList.appendChild(node);
  });
}

function runPaletteItem(item) {
  closePalette();
  if (item.url) {
    const tab = activeTab() || createTab({ focus: false });
    navigate(tab, item.url);
    return;
  }
  if (item.run) item.run();
}

function movePalette(delta) {
  const count = state.palette.items.length;
  if (!count) return;
  state.palette.index = (state.palette.index + delta + count) % count;
  $$(".palette-item", el.paletteList).forEach((node, i) => node.classList.toggle("is-active", i === state.palette.index));
  const active = $$(".palette-item", el.paletteList)[state.palette.index];
  if (active) active.scrollIntoView({ block: "nearest" });
}

function focusOmnibox() {
  el.omnibox.focus();
  el.omnibox.select();
}

/* ── wiring ──────────────────────────────────────────────────────────── */

function wireEvents() {
  $("#newTabBtn").addEventListener("click", () => createTab({}));
  el.omniboxForm.addEventListener("submit", (ev) => {
    ev.preventDefault();
    submitOmnibox();
  });
  el.omnibox.addEventListener("focus", () => {
    updateOmniboxBadge(activeTab());
    el.omnibox.select();
  });
  el.omnibox.addEventListener("blur", () => syncOmnibox());

  el.back.addEventListener("click", goBack);
  el.fwd.addEventListener("click", goForward);
  el.reload.addEventListener("click", reload);
  el.star.addEventListener("click", toggleBookmark);
  $("#paletteBtn").addEventListener("click", openPalette);
  el.panelBtn.addEventListener("click", () => togglePanel("history"));
  el.themeBtn.addEventListener("click", toggleTheme);
  $("#panelClose").addEventListener("click", closePanel);
  el.scrim.addEventListener("click", closePanel);

  el.historySearch.addEventListener("input", renderHistoryPanel);
  $("#clearHistory").addEventListener("click", async () => {
    await api.clearHistory();
    renderHistoryPanel();
    refreshStartPages();
    toast("Riwayat dibersihkan");
  });

  for (const tab of $$(".panel-tab")) {
    tab.addEventListener("click", () => selectPanelTab(tab.dataset.panel));
  }

  el.themeSelect.addEventListener("change", () => {
    state.settings.theme = el.themeSelect.value;
    applyTheme(state.settings.theme);
    saveSettings();
    refreshStartPages();
  });

  el.engineSelect.addEventListener("change", () => {
    state.settings.engine = el.engineSelect.value;
    saveSettings();
    refreshStartPages();
    toast(`Mesin pencari: ${el.engineSelect.selectedOptions[0].text}`);
  });

  el.paletteInput.addEventListener("input", () => {
    state.palette.index = 0;
    renderPalette(el.paletteInput.value);
  });

  el.paletteInput.addEventListener("keydown", (ev) => {
    if (ev.key === "ArrowDown") {
      ev.preventDefault();
      movePalette(1);
    } else if (ev.key === "ArrowUp") {
      ev.preventDefault();
      movePalette(-1);
    } else if (ev.key === "Enter") {
      ev.preventDefault();
      const item = state.palette.items[state.palette.index];
      if (item) runPaletteItem(item);
    } else if (ev.key === "Escape") {
      closePalette();
    }
  });

  el.palette.addEventListener("click", (ev) => {
    if (ev.target === el.palette) closePalette();
  });

  window.addEventListener("message", (ev) => {
    const data = ev.data;
    if (!data || !data.__rush) return;
    const tab = state.tabs.find((t) => {
      const iframe = t.view.querySelector("iframe");
      return iframe && iframe.contentWindow === ev.source;
    });

    if (data.type === "navigate" && data.url) {
      if (data.newTab) createTab({ url: data.url });
      else if (tab) navigate(tab, data.url);
      else navigate(activeTab() || createTab({ focus: false }), data.url);
    } else if (data.type === "external") {
      toast(`Tautan eksternal tidak dibuka: ${data.url}`);
    } else if (data.type === "focus-omnibox") {
      focusOmnibox();
    }
  });

  window.addEventListener("keydown", (ev) => {
    const mod = ev.ctrlKey || ev.metaKey;
    const key = ev.key.toLowerCase();

    if (mod && key === "t" && !ev.shiftKey) {
      ev.preventDefault();
      createTab({});
    } else if (mod && ev.shiftKey && key === "t") {
      ev.preventDefault();
      reopenTab();
    } else if (mod && key === "w") {
      ev.preventDefault();
      if (state.activeId) closeTab(state.activeId);
    } else if (mod && key === "l") {
      ev.preventDefault();
      focusOmnibox();
    } else if (mod && key === "r") {
      ev.preventDefault();
      reload();
    } else if (mod && key === "k") {
      ev.preventDefault();
      state.palette.open ? closePalette() : openPalette();
    } else if (mod && key === "b") {
      ev.preventDefault();
      togglePanel("history");
    } else if (mod && key === "d") {
      ev.preventDefault();
      toggleBookmark();
    } else if (mod && /^[1-9]$/.test(key)) {
      const tab = state.tabs[Number(key) - 1];
      if (tab) {
        ev.preventDefault();
        setActive(tab.id, { focus: false });
      }
    } else if (ev.altKey && ev.key === "ArrowLeft") {
      ev.preventDefault();
      goBack();
    } else if (ev.altKey && ev.key === "ArrowRight") {
      ev.preventDefault();
      goForward();
    } else if (ev.key === "Escape") {
      if (state.palette.open) closePalette();
      else if (el.panel.classList.contains("is-open")) closePanel();
    }
  });

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (state.settings.theme === "auto") applyTheme("auto");
  });
}

/* ── boot ────────────────────────────────────────────────────────────── */

function wireFrameNotice() {
  if (!el.frameNotice) return;
  el.openDirect?.addEventListener("click", () => {
    const url = el.frameNotice.dataset.url;
    if (url) window.open(url, "_blank", "noopener,noreferrer");
  });
  el.dismissNotice?.addEventListener("click", () => {
    state.noticeDismissed = true;
    el.frameNotice.hidden = true;
  });
}

async function boot() {
  loadSettings();
  wireEvents();

  const [history, bookmarks] = await Promise.all([api.getHistory(), api.getBookmarks()]);
  state.history = history;
  state.bookmarks = bookmarks;

  renderBookmarkBar();
  renderHistoryPanel();
  renderBookmarkPanel();
  updateStar();

  // The desktop shell passes a URL on the command line (`rush-browser example.com`) as
  // `?open=`, so the first tab starts on the requested page.
  const requested = new URLSearchParams(location.search).get("open");
  createTab({ focus: false, url: requested || undefined });
  setInterval(updateClocks, 15000);
  wireFrameNotice();

  document.documentElement.dataset.mode = MODE;

  if (MODE === "static") {
    el.healthLine.textContent = "mesin statis · tanpa proksi";
    return;
  }

  fetch("/api/health")
    .then((res) => res.json())
    .then((data) => {
      el.healthLine.textContent = `mesin ${data.engine} · v${data.version} · ${data.status}`;
    })
    .catch(() => {
      el.healthLine.textContent = "mesin tidak merespons";
    });
}

boot();
