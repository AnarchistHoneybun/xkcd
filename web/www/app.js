// xkcd chart playground: edit a spec, flip some toggles, get a chart.
import init, { render, template, version } from "./pkg/xkcd_web.js";

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => [...document.querySelectorAll(sel)];

const KINDS = ["bar", "line", "pie", "radar"];

const state = {
  kind: "bar",
  toggles: { dark: false, legend: true, uppercase: false, handDrawn: true },
  seed: 0, // 0 = the spec's own seed
  drafts: {}, // per chart type, so switching tabs never loses edits
  lastSvg: "",
};

const editor = $("#spec");
const preview = $("#preview");
const errorBox = $("#error");
const status = $("#status");

// ------------------------------------------------------------------ render

function draw() {
  const t = state.toggles;
  const started = performance.now();
  try {
    const svg = render(editor.value, t.dark, t.legend, t.uppercase, t.handDrawn, state.seed);
    state.lastSvg = svg;
    preview.innerHTML = svg;
    preview.classList.remove("stale");
    errorBox.hidden = true;
    status.textContent = `drawn in ${Math.max(1, Math.round(performance.now() - started))} ms`;
  } catch (err) {
    // Keep the last good chart on screen, faded, and say what's wrong.
    preview.classList.add("stale");
    if (!state.lastSvg) {
      preview.innerHTML = '<p class="loading">Nothing to draw yet: fix the spec on the left.</p>';
    }
    errorBox.textContent = String(err.message ?? err);
    errorBox.hidden = false;
    status.textContent = "fix the spec to redraw";
  }
  preview.classList.toggle("dark", t.dark);
  syncKindFromText();
  saveToUrl();
}

let pending = 0;
function drawSoon() {
  clearTimeout(pending);
  pending = setTimeout(draw, 120);
}

// ------------------------------------------------------------------ chart types

function setKind(kind, { load = true } = {}) {
  if (load && kind !== state.kind) {
    state.drafts[state.kind] = editor.value;
    editor.value = state.drafts[kind] ?? template(kind);
  }
  state.kind = kind;
  $$(".kind").forEach((b) => b.classList.toggle("active", b.dataset.kind === kind));
}

// If someone edits `type = "..."` by hand, follow along.
function syncKindFromText() {
  const m = editor.value.match(/^\s*"?type"?\s*[=:]\s*"(\w+)"/m);
  if (m && KINDS.includes(m[1]) && m[1] !== state.kind) setKind(m[1], { load: false });
}

// ------------------------------------------------------------------ toggles

function setToggle(name, on) {
  state.toggles[name] = on;
  const btn = $(`.toggle[data-toggle="${name}"]`);
  if (btn) btn.setAttribute("aria-pressed", String(on));
}

// ------------------------------------------------------------------ share links

function encode(obj) {
  const bytes = new TextEncoder().encode(JSON.stringify(obj));
  let bin = "";
  bytes.forEach((b) => (bin += String.fromCharCode(b)));
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decode(str) {
  const bin = atob(str.replace(/-/g, "+").replace(/_/g, "/"));
  const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
  return JSON.parse(new TextDecoder().decode(bytes));
}

let urlTimer = 0;
function saveToUrl() {
  clearTimeout(urlTimer);
  urlTimer = setTimeout(() => {
    const data = { k: state.kind, s: editor.value, t: state.toggles, seed: state.seed };
    history.replaceState(null, "", `#${encode(data)}`);
  }, 400);
}

function loadFromUrl() {
  if (location.hash.length < 2) return false;
  try {
    const data = decode(location.hash.slice(1));
    if (typeof data.s !== "string") return false;
    setKind(KINDS.includes(data.k) ? data.k : "bar", { load: false });
    editor.value = data.s;
    for (const [k, v] of Object.entries(data.t ?? {})) {
      if (k in state.toggles) setToggle(k, Boolean(v));
    }
    state.seed = Number.isInteger(data.seed) ? data.seed : 0;
    return true;
  } catch {
    return false;
  }
}

// ------------------------------------------------------------------ downloads

function chartTitle() {
  const m = editor.value.match(/^\s*"?title"?\s*[=:]\s*"([^"]*)"/m);
  const slug = (m?.[1] ?? "chart").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  return slug || "chart";
}

function download(blob, name) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

function downloadSvg() {
  if (!state.lastSvg) return;
  download(new Blob([state.lastSvg], { type: "image/svg+xml" }), `${chartTitle()}.svg`);
}

// Text is drawn as outlines, so the browser can rasterize the SVG exactly.
function downloadPng(scale = 2) {
  if (!state.lastSvg) return;
  const svgEl = preview.querySelector("svg");
  const w = Number(svgEl.getAttribute("width"));
  const h = Number(svgEl.getAttribute("height"));
  const url = URL.createObjectURL(new Blob([state.lastSvg], { type: "image/svg+xml" }));
  const img = new Image();
  img.onload = () => {
    const canvas = document.createElement("canvas");
    canvas.width = w * scale;
    canvas.height = h * scale;
    canvas.getContext("2d").drawImage(img, 0, 0, canvas.width, canvas.height);
    URL.revokeObjectURL(url);
    canvas.toBlob((blob) => download(blob, `${chartTitle()}.png`), "image/png");
  };
  img.src = url;
}

async function copyLink(btn) {
  clearTimeout(urlTimer);
  const data = { k: state.kind, s: editor.value, t: state.toggles, seed: state.seed };
  history.replaceState(null, "", `#${encode(data)}`);
  try {
    await navigator.clipboard.writeText(location.href);
    flash(btn, "Copied!");
  } catch {
    flash(btn, "Copy failed");
  }
}

function flash(btn, text) {
  const old = btn.textContent;
  btn.textContent = text;
  setTimeout(() => (btn.textContent = old), 1200);
}

// ------------------------------------------------------------------ wiring

function wire() {
  $$(".kind").forEach((b) =>
    b.addEventListener("click", () => {
      setKind(b.dataset.kind);
      draw();
    }),
  );

  $$(".toggle").forEach((b) =>
    b.addEventListener("click", () => {
      const name = b.dataset.toggle;
      setToggle(name, !state.toggles[name]);
      draw();
    }),
  );

  $("#reroll").addEventListener("click", () => {
    state.seed = 1 + Math.floor(Math.random() * 0xfffffffe);
    draw();
  });

  $("#reset").addEventListener("click", () => {
    editor.value = template(state.kind);
    delete state.drafts[state.kind];
    draw();
  });

  editor.addEventListener("input", drawSoon);

  // Tab indents instead of leaving the editor.
  editor.addEventListener("keydown", (e) => {
    if (e.key !== "Tab" || e.shiftKey || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    const { selectionStart: s, selectionEnd: end } = editor;
    editor.setRangeText("  ", s, end, "end");
    drawSoon();
  });

  $("#download-svg").addEventListener("click", downloadSvg);
  $("#download-png").addEventListener("click", () => downloadPng(2));
  $("#copy-link").addEventListener("click", (e) => copyLink(e.currentTarget));
}

async function main() {
  try {
    await init();
  } catch (err) {
    preview.innerHTML = `<p class="loading">Couldn't load the chart engine: ${err}</p>`;
    return;
  }
  $("#version").textContent = `v${version()}`;
  wire();
  if (!loadFromUrl()) {
    setKind("bar", { load: false });
    editor.value = template("bar");
  }
  draw();
}

main();
