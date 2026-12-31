"use strict";
// [title, text, picture, functions]
const GROUPS = [
  ["At a glance", "Memory in use and old temporary files, and what to do about them.", "home", ["Health check", "Boost", "Smart boost", "Time in each app"]],
  ["Storage", "See what fills the disk and make room.", "storage", ["Deep cleanup", "What fills the disk", "Large files", "Duplicate files", "Downloaded files"]],
  ["Apps", "What is open, what starts with Windows, and what you no longer use.", "processes", ["Processes", "Startup apps", "Uninstall apps", "What they leave behind"]],
  ["Protection", "The state of Windows, and why the Internet is not working.", "protection", ["Virus scan", "Windows Update", "Connection check", "Speed test", "Drivers", "Pop-ups", "Taskbar"]],
  ["Tools", "Small things within reach.", "tools", ["Capture the screen", "Read text on the screen", "Desktop bar", "Tools for selected text", "Your own links"]],
];
const still = matchMedia("(prefers-reduced-motion: reduce)");
const $ = id => document.getElementById(id);

/* Language: the one of the link (?lang=es), the one chosen before, or the one of the browser */
const menu = $("lang"), choices = [...document.querySelectorAll("#langs button")], groups = $("groups"), stage = $("stage");
// Those with pictures of their own: the languages of the published program.
const picture = code => code === "es" ? "es" : "en";
let watching = [];
const closest = tag => choices.map(b => b.lang).find(l => tag && l.slice(0, 2) === tag.slice(0, 2).toLowerCase());
function speak(code) {
  const text = TEXT[code];
  document.documentElement.lang = code;
  for (const b of choices) {
    b.toggleAttribute("aria-current", b.lang === code);
    if (b.lang === code) menu.firstElementChild.firstElementChild.textContent = b.textContent;
  }
  for (const e of document.querySelectorAll("[data-t]")) {
    e.dataset.en ??= e.innerHTML;
    e.innerHTML = text?.[e.dataset.t] ?? e.dataset.en;
  }
  for (const [selector, name, key] of [["[data-t-alt]", "alt", "tAlt"], ["[data-t-label]", "aria-label", "tLabel"]]) {
    for (const e of document.querySelectorAll(selector)) {
      e.dataset.was ??= e.getAttribute(name);
      e.setAttribute(name, text?.[e.dataset[key]] ?? e.dataset.was);
    }
  }
  for (const e of document.querySelectorAll("[data-shot]")) e.src = `site/${e.dataset.shot}-${picture(code)}.webp`;
  shelf(code);
  $("clock").textContent = new Date().toLocaleTimeString(code, { hour: "numeric", minute: "2-digit" }) + "\n" + new Date().toLocaleDateString(code);
}
const unfold = open => menu.firstElementChild.setAttribute("aria-expanded", open);
menu.addEventListener("click", e => {
  const b = e.target.closest("button");
  // A mouse has already opened it by passing over
  if (!b?.lang) return unfold(e.pointerType === "mouse" || menu.firstElementChild.getAttribute("aria-expanded") !== "true");
  speak(b.lang);
  unfold(false);
  menu.firstElementChild.focus();
  try { localStorage.setItem("rustymanager-lang", b.lang) } catch {}
});
for (const [event, open] of [["pointerenter", true], ["pointerleave", false]]) menu.addEventListener(event, e => e.pointerType === "mouse" && unfold(open));
addEventListener("pointerdown", e => menu.contains(e.target) || unfold(false));
menu.addEventListener("keydown", e => { if (e.key === "Escape") { unfold(false); menu.firstElementChild.focus() } });
menu.addEventListener("focusout", e => e.relatedTarget && !menu.contains(e.relatedTarget) && unfold(false));

/* What it does: each group brings its picture */
function shelf(code) {
  watching.forEach(w => w.disconnect());
  const all = GROUPS.map((g, i) => [...(TEXT[code]?.groups[i] ?? [g[0], g[1], g[3]]), g[2]]);
  const shot = name => `<img src="site/${name}-${picture(code)}.webp" width="570" height="830" loading="lazy" alt="">`;
  groups.innerHTML = all.map(([title, text, list, name]) => `<div class="group"><h3>${title}</h3><p>${text}</p><ul>${list.map(x => `<li>${x}</li>`).join("")}</ul>${shot(name)}</div>`).join("");
  stage.innerHTML = GROUPS.map(g => shot(g[2])).join("");
  const pictures = [...stage.children];
  pictures[0].classList.add("on");
  watching = [...groups.children].map((g, i) => {
    const show = () => pictures.forEach((p, k) => p.classList.toggle("on", k === i));
    g.addEventListener("pointerenter", show);
    const w = new IntersectionObserver(([e]) => e.isIntersecting && show(), { rootMargin: "-45% 0px -50% 0px" });
    w.observe(g);
    return w;
  });
}

/* The fleet: 241 MB / 2.1 MB. And the landing */
$("fleet").innerHTML = Array.from({ length: 115 }, (_, i) => `<i style="--i:${i}"></i>`).join("");
for (const [element, name] of [[$("fleet"), "fly"], [document.querySelector(".bar"), "land"]]) {
  new IntersectionObserver(([e], seen) => {
    if (e.isIntersecting) { element.classList.add(name); seen.disconnect() }
  }, { threshold: .2 }).observe(element);
}

{
  let saved = null;
  try { saved = localStorage.getItem("rustymanager-lang") } catch {}
  speak([new URLSearchParams(location.search).get("lang"), saved, ...navigator.languages].map(closest).find(Boolean) ?? "en");
}

/* The sky: a rocket that goes after what is left over */
{
  const canvas = $("sky"), hero = document.querySelector(".hero"), c = canvas.getContext("2d"), rocket = new Image();
  const NAMES = [".tmp", ".log", ".dmp", "cache", ".old", ".bak"];
  const rand = (a, b) => a + Math.random() * (b - a);
  let W = 0, H = 0, stars = [], clouds = [], junk = [], dust = [], pointer = null, moved = -1e9, boost = 0, last = 0, frame = 0, seen = true;
  const r = { x: 0, y: 0, vx: 60, vy: -60, angle: -Math.PI / 4 };

  // Away from the words: at the right, or below them on a phone
  const words = document.querySelector(".pitch");
  const room = () => {
    const top = words.offsetTop + words.offsetHeight + 60;
    return W > 860 ? { x: W * .56, y: 90, w: W * .4, h: H - 230 } : { x: 40, y: top, w: W - 80, h: Math.max(20, H - top - 80) };
  };
  const place = j => { const a = room(); return Object.assign(j, { x: rand(a.x, a.x + a.w), y: rand(a.y, a.y + a.h), born: performance.now() + rand(0, 600) }) };
  const sheet = i => place({ name: NAMES[i % NAMES.length], turn: rand(-.4, .4), spin: rand(-.2, .2), phase: rand(0, 7) });

  function size() {
    const scale = Math.min(devicePixelRatio, 2);
    W = hero.clientWidth; H = hero.clientHeight;
    canvas.width = W * scale; canvas.height = H * scale;
    c.setTransform(scale, 0, 0, scale, 0, 0);
    stars = Array.from({ length: Math.round(W / 11) }, () => ({ x: rand(0, W), y: rand(0, H * .75), r: rand(.6, 1.9), z: rand(.3, 1) }));
    clouds = Array.from({ length: 5 }, (_, i) => ({ x: W * i / 4 + rand(-60, 60), y: H - rand(20, 120), s: rand(.8, 1.7), z: rand(.4, 1) }));
    junk = Array.from({ length: W > 860 ? 9 : 5 }, (_, i) => sheet(i));
    const a = room();
    r.x = a.x + a.w / 2; r.y = a.y + a.h / 2;
    if (still.matches) draw(performance.now() + 2000);
  }

  function step(dt, now) {
    boost = Math.max(0, boost - dt);
    // With no pointer it goes by itself, to the nearest one
    let to = now - moved < 2500 ? pointer : null;
    to ??= junk.filter(j => now > j.born).sort((a, b) => Math.hypot(a.x - r.x, a.y - r.y) - Math.hypot(b.x - r.x, b.y - r.y))[0] ?? { x: W * .75, y: H * .4 };
    const far = Math.hypot(to.x - r.x, to.y - r.y), top = (boost ? 900 : 330) * Math.min(1, .25 + far / 160);
    const pull = 1 - Math.exp(-dt * 2.6);
    r.vx += ((to.x - r.x) / (far || 1) * top - r.vx) * pull;
    r.vy += ((to.y - r.y) / (far || 1) * top - r.vy) * pull;
    r.x += r.vx * dt; r.y += r.vy * dt;
    const turn = Math.atan2(Math.sin(Math.atan2(r.vy, r.vx) - r.angle), Math.cos(Math.atan2(r.vy, r.vx) - r.angle));
    r.angle += turn * (1 - Math.exp(-dt * 9));
    const speed = Math.hypot(r.vx, r.vy);
    if (Math.random() < dt * (boost ? 130 : 45)) dust.push({ x: r.x - Math.cos(r.angle) * 44, y: r.y - Math.sin(r.angle) * 44, vx: -r.vx * .15 + rand(-22, 22), vy: -r.vy * .15 + rand(-22, 22), r: rand(3, boost ? 11 : 7), age: 0, life: rand(.4, .9), fire: true });
    for (const j of junk) {
      j.turn += j.spin * dt;
      if (now > j.born && Math.hypot(j.x - r.x, j.y - r.y) < 46) {
        for (let i = 0; i < 12; i++) dust.push({ x: j.x, y: j.y, vx: rand(-150, 150) + r.vx * .3, vy: rand(-150, 150) + r.vy * .3, r: rand(2, 6), age: 0, life: rand(.3, .8) });
        place(j).born = now + rand(900, 2600);
      }
    }
    for (const d of dust) { d.age += dt; d.x += d.vx * dt; d.y += d.vy * dt }
    dust = dust.filter(d => d.age < d.life);
    // The sky goes by, faster in a boost
    const by = (12 + speed * (boost ? .5 : .06)) * dt;
    for (const s of stars) { s.x -= by * s.z; s.y += by * s.z * .5; if (s.x < -60) s.x = W + 5; if (s.y > H * .78) s.y = 0 }
    for (const k of clouds) { k.x -= by * k.z * .8; if (k.x < -240 * k.s) k.x = W + 200 * k.s }
  }

  function draw(now) {
    c.clearRect(0, 0, W, H);
    for (const s of stars) {
      c.globalAlpha = (1 - s.y / (H * .78)) * .9;
      c.fillStyle = "#fff";
      const long = boost ? 40 * s.z * Math.min(1, boost * 2) : 0;
      c.beginPath();
      c.ellipse(s.x + long / 2, s.y - long / 4, s.r + long / 2, s.r, -.46, 0, 7);
      c.fill();
    }
    c.fillStyle = "#fff";
    for (const k of clouds) {
      c.globalAlpha = .1 + .16 * k.z;
      c.beginPath();
      for (const [x, y, q] of [[-80, 8, 34], [-36, -10, 46], [20, -20, 56], [74, 2, 38]]) c.moveTo(k.x + (x + q) * k.s, k.y + y * k.s), c.arc(k.x + x * k.s, k.y + y * k.s, q * k.s, 0, 7);
      c.fill();
    }
    c.textAlign = "center";
    c.font = "600 12px Figtree, sans-serif";
    for (const j of junk) {
      const t = Math.min(1, (now - j.born) / 400);
      if (t <= 0) continue;
      c.save();
      c.globalAlpha = t;
      c.translate(j.x, j.y + Math.sin(now / 900 + j.phase) * 7);
      c.rotate(j.turn);
      c.scale(.6 + .4 * t, .6 + .4 * t);
      c.fillStyle = "#dfeaff";
      c.beginPath(); c.moveTo(-21, -27); c.lineTo(9, -27); c.lineTo(21, -15); c.lineTo(21, 27); c.lineTo(-21, 27); c.fill();
      c.fillStyle = "#9dbcf5";
      c.beginPath(); c.moveTo(9, -27); c.lineTo(21, -15); c.lineTo(9, -15); c.fill();
      c.fillStyle = "#1a2fb4";
      c.fillText(j.name, 0, 9);
      c.restore();
    }
    for (const d of dust) {
      const t = d.age / d.life;
      c.globalAlpha = 1 - t;
      c.fillStyle = d.fire ? t < .35 ? "#ffd98a" : "#ff8a3d" : "#fff";
      c.beginPath(); c.arc(d.x, d.y, d.r * (1 - t * .6), 0, 7); c.fill();
    }
    c.globalAlpha = 1;
    if (rocket.complete && rocket.naturalWidth) {
      const side = W > 860 ? 128 : 92;
      c.save();
      c.translate(r.x, r.y);
      // The drawing points up and to the right
      c.rotate(r.angle + Math.PI / 4);
      c.drawImage(rocket, -side / 2, -side / 2, side, side);
      c.restore();
    }
  }

  function tick(now) {
    frame = 0;
    if (!seen || still.matches) return;
    step(Math.min(.04, (now - last) / 1000), now);
    last = now;
    draw(now);
    frame = requestAnimationFrame(tick);
  }
  const wake = () => { if (!frame) { last = performance.now(); frame = requestAnimationFrame(tick) } };

  const aim = e => { const b = canvas.getBoundingClientRect(); pointer = { x: e.clientX - b.left, y: e.clientY - b.top }; moved = performance.now() };
  hero.addEventListener("pointermove", aim);
  canvas.addEventListener("pointerdown", e => { aim(e); boost = 1 });
  hero.addEventListener("pointerleave", () => moved = -1e9);
  new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen) wake() }).observe(hero);
  new ResizeObserver(size).observe(hero);
  still.addEventListener("change", () => { size(); wake() });
  rocket.onload = () => still.matches && draw(performance.now() + 2000);
  rocket.src = "site/logo.svg?v=2";
}
