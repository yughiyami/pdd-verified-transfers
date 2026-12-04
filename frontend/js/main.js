import { api, session, ApiError } from "./api.js";
import { formatCents, parseMoneyToCents } from "./money.js";
import { describeError } from "./messages.js";

const $app = document.getElementById("app");
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const fmtDate = (ms) => new Date(ms).toLocaleString("es-PE", { dateStyle: "medium", timeStyle: "short" });

const ICONS = {
  home: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 11l9-8 9 8M5 10v10h14V10"/></svg>',
  send: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12h15M13 6l6 6-6 6"/></svg>',
  list: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/></svg>',
  shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M8.5 12l2.5 2.5 4.5-5"/></svg>',
};

const SEAL = `<svg class="seal" viewBox="0 0 100 100" role="img" aria-label="Sello de verificación">
  <circle cx="50" cy="50" r="46" fill="#f4e9c9" stroke="#b8892b" stroke-width="3"/>
  <circle cx="50" cy="50" r="38" fill="none" stroke="#b8892b" stroke-width="1.2" stroke-dasharray="2 3"/>
  <path d="M31 51l13 13 25-29" fill="none" stroke="#0d7a5e" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
</svg>`;

function toast(msg) {
  const t = document.getElementById("toast");
  t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), 3200);
}

// ------------------------------------------------------------------ shell
function shell(active, inner) {
  const s = session.get();
  const nav = [["#/", "Resumen", "home"], ["#/transferir", "Transferir", "send"], ["#/historial", "Historial", "list"], ["#/verificacion", "Verificación", "shield"]]
    .map(([h, l, i]) => `<a href="${h}" ${active === h ? 'aria-current="page"' : ""}>${ICONS[i]}<span>${l}</span></a>`).join("");
  return `<div class="shell">
    <aside class="rail">
      <a class="brand" href="#/" aria-label="Libro Mayor, inicio">
        <span class="brand-mark"><svg width="20" height="20" viewBox="0 0 32 32"><path d="M8 17l6 6 10-13" fill="none" stroke="#d6a845" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"/></svg></span>
        <span class="brand-name">Libro Mayor<small>transferencias verificadas</small></span>
      </a>
      <nav class="nav" aria-label="Principal">${nav}</nav>
      <div class="rail-foot"><div class="who">Sesión de<br><strong>${esc(s?.user?.display_name)}</strong></div><button class="btn ghost" id="logout">Cerrar sesión</button></div>
    </aside>
    <main class="main" id="main" tabindex="-1">${inner}</main>
  </div>`;
}

function bindShell() {
  document.getElementById("logout")?.addEventListener("click", async () => {
    try { await api.logout(); } catch { /* ignore */ }
    session.clear(); location.hash = "#/login";
  });
}

function pageHead(title, sub, extra = "") {
  return `<header class="page-head"><div><h1>${title}</h1>${sub ? `<p>${sub}</p>` : ""}</div>${extra}</header>`;
}

async function guard(fn) {
  try { return await fn(); } catch (e) {
    if (e instanceof ApiError && e.code === "unauthenticated") { session.clear(); location.hash = "#/login"; return null; }
    throw e;
  }
}

// ------------------------------------------------------------------ login
const DEMO = [["ana", "Ana Torres"], ["bruno", "Bruno Salas"], ["carla", "Carla Quispe"], ["diego", "Diego Rojas"]];

function viewLogin() {
  $app.innerHTML = `<div class="login">
    <section class="login-art" aria-label="Presentación">
      <a class="brand" href="#/login"><span class="brand-mark"><svg width="20" height="20" viewBox="0 0 32 32"><path d="M8 17l6 6 10-13" fill="none" stroke="#d6a845" stroke-width="3.4" stroke-linecap="round" stroke-linejoin="round"/></svg></span><span class="brand-name">Libro Mayor</span></a>
      <div>
        <h1>El dinero se mueve solo cuando las cuentas cuadran.</h1>
        <p>El corazón de cada transferencia no se probó con ejemplos: se demostró matemáticamente con Verus. Aquí puedes ver qué está demostrado y qué solo está probado.</p>
      </div>
      <div class="proof" aria-hidden="true">
        <div><b>ensures</b> r is Ok &lt;==&gt; spec_allowed(…)</div>
        <div><b>ensures</b> total(después) == total(antes)</div>
        <div class="ok">verification results:: verified, 0 errors</div>
      </div>
    </section>
    <section class="login-form"><div class="login-card">
      <h2>Ingresa a tu banca</h2><p class="muted" style="margin-bottom:1.5rem">Usa uno de los usuarios de demostración.</p>
      <div id="login-error"></div>
      <form id="login" novalidate>
        <div class="field"><label for="u">Usuario</label><input class="input" id="u" name="u" autocomplete="username" autocapitalize="none" required></div>
        <div class="field"><label for="p">Contraseña</label><input class="input" id="p" name="p" type="password" autocomplete="current-password" required></div>
        <button class="btn" style="width:100%" type="submit">Ingresar</button>
      </form>
      <div class="demo"><p>Usuarios de demostración (contraseña <span class="mono">demo1234</span>)</p>
        <div class="demo-list">${DEMO.map(([u, n]) => `<button type="button" data-u="${u}">${n}</button>`).join("")}</div></div>
    </div></section></div>`;
  const form = document.getElementById("login");
  document.querySelectorAll("[data-u]").forEach((b) => b.addEventListener("click", () => {
    form.u.value = b.dataset.u; form.p.value = "demo1234"; form.p.focus();
  }));
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const btn = form.querySelector("button[type=submit]"); btn.disabled = true;
    try {
      const r = await api.login(form.u.value.trim(), form.p.value);
      session.set({ token: r.token, user: r.user }); location.hash = "#/";
    } catch (e) {
      const d = describeError(e.code);
      document.getElementById("login-error").innerHTML = `<div class="alert bad" role="alert"><strong>${esc(d.title)}</strong><span>${esc(d.hint)}</span></div>`;
    } finally { btn.disabled = false; }
  });
}

// -------------------------------------------------------------- dashboard
function greeting() { const h = new Date().getHours(); return h < 12 ? "Buenos días" : h < 19 ? "Buenas tardes" : "Buenas noches"; }

function accountRow(a, limit) {
  const used = Math.min(100, Math.round((a.daily_sent_cents / limit) * 100));
  return `<li><div>
      <div class="acct-name">${esc(a.label)} <span class="chip ${a.active ? "" : "frozen"}">${a.active ? "Activa" : "Congelada"}</span></div>
      <div class="acct-no num">N.º ${a.id}</div>
      <div class="acct-meta"><div class="meter" role="img" aria-label="Usado hoy ${used}%"><i style="width:${used}%"></i></div>
        <span class="meter-label num">Hoy enviaste ${formatCents(a.daily_sent_cents)} de ${formatCents(limit)}</span></div>
    </div><div class="amount num">${formatCents(a.balance_cents)}</div></li>`;
}

function historyRow(e) {
  const out = e.direction === "out";
  const who = out ? `${e.to_holder} · ${e.to_label} (${e.to_account})` : `${e.from_holder} · ${e.from_label} (${e.from_account})`;
  return { out, who };
}

async function viewDashboard() {
  const s = session.get();
  $app.innerHTML = shell("#/", pageHead("Cargando…", ""));
  bindShell();
  const data = await guard(async () => ({ acc: await api.accounts(), hist: await api.history() }));
  if (!data) return;
  const { acc, hist } = data;
  const total = acc.accounts.reduce((n, a) => n + a.balance_cents, 0);
  const recent = hist.entries.slice(0, 5);
  $app.innerHTML = shell("#/", `
    ${pageHead(`${greeting()}, ${esc(s.user.display_name.split(" ")[0])}`, "Este es el estado de tus cuentas.", '<a class="btn brass" href="#/transferir">Nueva transferencia</a>')}
    <div class="total"><div class="amount num">${formatCents(total)}</div><span class="muted">saldo total en ${acc.accounts.length} cuentas</span></div>
    <h2 class="section-title">Mis cuentas</h2>
    <div class="sheet"><ul class="ledger">${acc.accounts.map((a) => accountRow(a, acc.daily_limit_cents)).join("")}</ul></div>
    <h2 class="section-title">Últimos movimientos <a href="#/historial" style="font-size:.9rem;font-family:var(--sans)">Ver todo</a></h2>
    <div class="sheet"><ul class="ledger">${recent.length ? recent.map((e) => {
      const { out, who } = historyRow(e);
      return `<li><div><div class="acct-name">${out ? "Enviaste a" : "Recibiste de"} ${esc(who)}</div><div class="acct-no">${fmtDate(e.timestamp)}</div></div>
        <div class="amount num ${out ? "out" : "in"}">${out ? "−" : "+"}${formatCents(e.amount_cents)}</div></li>`;
    }).join("") : '<li class="empty" style="display:block">Aún no hay movimientos. Haz tu primera transferencia.</li>'}</ul></div>`);
  bindShell();
}

// --------------------------------------------------------------- transfer
async function viewTransfer() {
  $app.innerHTML = shell("#/transferir", pageHead("Cargando…", ""));
  bindShell();
  const acc = await guard(() => api.accounts());
  if (!acc) return;
  const options = acc.accounts.map((a) => `<option value="${a.id}">${esc(a.label)} · ${a.id} · ${formatCents(a.balance_cents)}${a.active ? "" : " (congelada)"}</option>`).join("");
  $app.innerHTML = shell("#/transferir", `
    ${pageHead("Transferir dinero", "Entre tus cuentas o a otra persona. Cada operación se valida con el núcleo verificado antes de guardarse.")}
    <div id="receipt"></div>
    <div class="two">
      <form class="sheet form-card" id="tx" novalidate>
        <div id="tx-error"></div>
        <div class="field"><label for="from">Cuenta de origen</label><select class="input" id="from">${options}</select></div>
        <div class="field"><label for="to">Cuenta de destino</label>
          <input class="input num" id="to" inputmode="numeric" autocomplete="off" placeholder="Número de cuenta, por ejemplo 200">
          <span class="hint" id="holder" aria-live="polite"></span></div>
        <div class="field"><label for="amount">Monto</label>
          <div class="amount-wrap"><input class="input big num" id="amount" inputmode="decimal" autocomplete="off" placeholder="0.00"></div>
          <span class="hint" id="amount-hint">Hasta 2 decimales. Por ejemplo: 150.50</span></div>
        <button class="btn" type="submit" id="send">Enviar transferencia</button>
      </form>
      <aside class="sheet slip" aria-label="Resumen de la operación"><h2>Resumen</h2>
        <dl><div><dt>Desde</dt><dd id="s-from">—</dd></div><div><dt>Hacia</dt><dd id="s-to">—</dd></div>
        <div><dt>Monto</dt><dd class="big num" id="s-amount">S/ 0.00</dd></div>
        <div><dt>Saldo después</dt><dd class="num" id="s-after">—</dd></div></dl>
        <p class="muted" style="margin-top:1rem;font-size:.85rem">Si algo no cumple las reglas, nada se mueve: la cuenta queda exactamente igual.</p></aside>
    </div>`);
  bindShell();
  const f = { from: $v("from"), to: $v("to"), amount: $v("amount") };
  const byId = Object.fromEntries(acc.accounts.map((a) => [a.id, a]));
  let holderTimer;
  const refresh = () => {
    const src = byId[f.from.value];
    const cents = parseMoneyToCents(f.amount.value);
    $v("s-from").textContent = src ? `${src.label} · ${src.id}` : "—";
    $v("s-to").textContent = f.to.value ? `Cuenta ${f.to.value}` : "—";
    $v("s-amount").textContent = formatCents(cents ?? 0);
    $v("s-after").textContent = src && cents !== null ? formatCents(src.balance_cents - cents) : "—";
    $v("amount-hint").textContent = f.amount.value && cents === null ? "Escribe un monto válido, con hasta 2 decimales." : "Hasta 2 decimales. Por ejemplo: 150.50";
  };
  f.from.addEventListener("change", refresh); f.amount.addEventListener("input", refresh);
  f.to.addEventListener("input", () => {
    refresh(); clearTimeout(holderTimer);
    const h = $v("holder"); const id = f.to.value.trim();
    if (!/^\d+$/.test(id)) { h.textContent = ""; h.className = "hint"; return; }
    holderTimer = setTimeout(async () => {
      try { const r = await api.holder(id); h.className = "hint holder-ok"; h.textContent = `${r.holder} · ${r.label}`; }
      catch { h.className = "hint holder-bad"; h.textContent = "No encontramos esa cuenta."; }
    }, 250);
  });
  refresh();
  document.getElementById("tx").addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const err = document.getElementById("tx-error"); err.innerHTML = ""; document.getElementById("receipt").innerHTML = "";
    const cents = parseMoneyToCents(f.amount.value);
    const to = Number(f.to.value.trim());
    if (cents === null || !/^\d+$/.test(f.to.value.trim())) {
      const d = describeError("bad_request");
      err.innerHTML = `<div class="alert warn" role="alert"><strong>${d.title}</strong><span>Escribe un número de cuenta y un monto válidos.</span></div>`; return;
    }
    const btn = document.getElementById("send"); btn.disabled = true;
    try {
      const r = await api.transfer(Number(f.from.value), to, cents);
      const e = r.entry;
      document.getElementById("receipt").innerHTML = `<section class="sheet receipt" aria-live="polite">${SEAL}<div>
        <h2>Transferencia realizada</h2>
        <dl class="num"><dt>Monto</dt><dd>${formatCents(e.amount_cents)}</dd><dt>Desde</dt><dd>Cuenta ${e.from_account}</dd><dt>Hacia</dt><dd>Cuenta ${e.to_account}</dd>
        <dt>Operación</dt><dd>N.º ${e.entry_id} · ${fmtDate(e.timestamp)}</dd></dl></div></section>`;
      toast("Transferencia realizada");
      f.amount.value = ""; f.to.value = ""; $v("holder").textContent = "";
      const fresh = await api.accounts();
      fresh.accounts.forEach((a) => (byId[a.id] = a));
      f.from.innerHTML = fresh.accounts.map((a) => `<option value="${a.id}" ${String(a.id) === f.from.value ? "selected" : ""}>${esc(a.label)} · ${a.id} · ${formatCents(a.balance_cents)}${a.active ? "" : " (congelada)"}</option>`).join("");
      refresh();
    } catch (e) {
      if (e.code === "unauthenticated") { session.clear(); location.hash = "#/login"; return; }
      const d = describeError(e.code);
      err.innerHTML = `<div class="alert bad" role="alert"><strong>${esc(d.title)}</strong><span>${esc(d.hint)}</span></div>`;
    } finally { btn.disabled = false; }
  });
}
function $v(id) { return document.getElementById(id); }

// ---------------------------------------------------------------- history
async function viewHistory() {
  $app.innerHTML = shell("#/historial", pageHead("Cargando…", ""));
  bindShell();
  const h = await guard(() => api.history());
  if (!h) return;
  $app.innerHTML = shell("#/historial", `${pageHead("Historial", "Todos los movimientos de tus cuentas, del más reciente al más antiguo.")}
    <div class="sheet">${h.entries.length ? `<table class="table"><thead><tr><th>Fecha</th><th>Detalle</th><th>Operación</th><th class="r">Monto</th></tr></thead><tbody>
    ${h.entries.map((e) => {
      const { out, who } = historyRow(e);
      return `<tr><td class="num">${fmtDate(e.timestamp)}</td><td><span class="chip ${out ? "out" : "in"}">${out ? "Enviada" : "Recibida"}</span> ${esc(who)}</td>
        <td class="num muted">N.º ${e.entry_id}</td><td class="r amount num ${out ? "out" : "in"}" style="font-size:1.15rem">${out ? "−" : "+"}${formatCents(e.amount_cents)}</td></tr>`;
    }).join("")}</tbody></table>` : '<p class="empty">Todavía no hay movimientos.</p>'}</div>`);
  bindShell();
}

// ----------------------------------------------------------- verification
function bar(label, value, total, cls) {
  const pct = total ? Math.round((value / total) * 100) : 0;
  return `<div class="bar-row"><span>${label}</span><div class="bar ${cls}" role="img" aria-label="${value} de ${total}"><i style="width:${pct}%"></i></div><strong class="num">${value}/${total}</strong></div>`;
}

async function viewVerification() {
  $app.innerHTML = shell("#/verificacion", pageHead("Cargando…", ""));
  bindShell();
  let r;
  try { r = await api.verification(); } catch {
    $app.innerHTML = shell("#/verificacion", `${pageHead("Verificación", "")}<div class="alert warn"><strong>El recibo todavía no se generó</strong><span>Ejecuta scripts/run-all.sh para producir results/receipt.json.</span></div>`);
    bindShell(); return;
  }
  const v = r.verification, m = r.mutation, b = r.baseline;
  const badge = (s) => `<span class="badge ${s === "FORMALLY VERIFIED" ? "formal" : s === "EMPIRICALLY TESTED" ? "empirical" : "failed"}">${s === "FORMALLY VERIFIED" ? "VERIFICADO FORMALMENTE" : s === "EMPIRICALLY TESTED" ? "PROBADO EMPÍRICAMENTE" : "FALLÓ"}</span>`;
  $app.innerHTML = shell("#/verificacion", `
    <section class="cert-head">${SEAL}<div><h1>Recibo de verificación</h1>
      <p>Qué se demostró con Verus, qué solo se probó con pruebas y qué se asume. Generado a partir de ejecuciones reales el ${fmtDate(Date.parse(r.generated_at))}.</p></div></section>
    <div class="facts">
      <div class="fact"><b class="num">${r.counts.formally_verified}</b><span>requisitos verificados formalmente</span></div>
      <div class="fact"><b class="num">${r.counts.empirically_tested}</b><span>requisitos probados empíricamente</span></div>
      <div class="fact"><b class="num">${(v.time_ms / 1000).toFixed(1)} s</b><span>verificación completa${v.mean_seconds ? ` (media ${Number(v.mean_seconds).toFixed(2)} s ± ${Number(v.stdev_seconds).toFixed(2)})` : ""}</span></div>
      <div class="fact"><b class="num">${m.killed}/${m.mutants_total}</b><span>errores plantados detectados (${(m.mutation_score * 100).toFixed(0)} %)</span></div>
      <div class="fact"><b class="num">${r.tests.totals.passed}</b><span>pruebas pasan · ${r.tests.proptest_cases_total.toLocaleString("es-PE")} casos aleatorios</span></div>
    </div>
    <h2 class="section-title">Requisitos</h2>
    <div class="sheet">${r.requirements.map((q) => `<details class="req"><summary><span class="rid">${q.id}</span><span class="rtitle">${esc(q.title)}</span>${badge(q.status)}</summary>
      <div class="detail"><p>${esc(q.statement)}</p>
      ${q.clauses.length ? `<div><h4>Cláusulas ensures en el código</h4><ul>${q.clauses.map((c) => `<li><code>${c.id}</code> ${esc(c.location)}</li>`).join("")}</ul></div>` : ""}
      <div><h4>Pruebas asociadas</h4><ul>${q.tests.map((t) => `<li><code>${esc(t.name)}</code> ${t.result === "ok" ? "✓" : "✗"}</li>`).join("")}</ul></div>
      ${q.mutants_killed.length ? `<div><h4>Errores plantados que Verus rechazó</h4><p>${q.mutants_killed.join(", ")}</p></div>` : ""}
      ${q.depends_on_trusted.length ? `<div><h4>Depende de piezas confiables</h4><p>${q.depends_on_trusted.join(", ")}</p></div>` : ""}</div></details>`).join("")}</div>
    ${b ? `<h2 class="section-title">Antes y después: 7 errores realistas en la versión ingenua</h2>
    <div class="sheet"><div class="bars">
      ${bar("Pruebas de ejemplo", b.caught_by_example_tests, b.bugs_planted, "t")}
      ${bar("Pruebas de propiedades", b.caught_by_property_tests, b.bugs_planted, "p")}
      ${bar("Verus", b.caught_by_verus, b.bugs_planted, "v")}</div>
      <p class="note">La versión ingenua pasa ${b.naive_v0_example_tests.passed} de ${b.naive_v0_example_tests.passed + b.naive_v0_example_tests.failed} pruebas de ejemplo, pero Verus la rechaza.</p></div>` : ""}
    <h2 class="section-title">Piezas de confianza (no demostradas)</h2>
    <div class="sheet"><ul class="ledger">${r.trusted_pieces.map((t) => `<li><div><div class="acct-name">${esc(t.name)}</div><div class="acct-no">${t.id} · ${t.tests.length} pruebas</div></div><span class="badge empirical">${t.status === "TESTED" ? "PROBADA" : "SIN PRUEBAS"}</span></li>`).join("")}</ul>
      <p class="note" style="padding-top:1rem">${esc(r.assumptions)}</p></div>`);
  bindShell();
}

// ----------------------------------------------------------------- router
const routes = { "#/": viewDashboard, "#/transferir": viewTransfer, "#/historial": viewHistory, "#/verificacion": viewVerification };

async function route() {
  const hash = location.hash || "#/";
  const authed = !!session.get()?.token;
  if (hash === "#/login") { if (authed) { location.hash = "#/"; return; } viewLogin(); return; }
  if (!authed) { location.hash = "#/login"; return; }
  const view = routes[hash] ?? viewDashboard;
  try { await view(); document.getElementById("main")?.focus({ preventScroll: true }); }
  catch (e) { toast(describeError(e.code).title); }
}
window.addEventListener("hashchange", route);
route();
