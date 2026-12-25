(() => {
  'use strict';

  const root = document.getElementById('stackRoot');
  const stage = document.getElementById('stackStage');
  const canvas = document.getElementById('stackCanvas');
  const slot = document.getElementById('stackSlot');
  const list = document.getElementById('stackList');
  const fill = document.getElementById('stackFill');
  const now = document.getElementById('stackNow');
  const modeBtn = document.getElementById('stackMode');
  const modeWord = document.getElementById('stackModeWord');
  if (!root || !stage || !canvas) return;

  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const INTRO = {
    head: 'What happens when you *hold*.',
    body: 'Five native Rust layers take you from shortcut to window switch in one motion. Follow the sequence, drag to inspect, or pin any layer.'
  };

  const LAYERS = [
    {
      title: 'Trigger',
      tag: 'Hook + IPC',
      pattern: 'dots',
      head: 'Opens right *under* your pointer.',
      body: 'Hold Ctrl + Alt or the side mouse button on Windows, or your own shortcut on Hyprland and Sway. No hunting for a corner.',
      metric: 'spoke-win hooks · spoke-linux IPC'
    },
    {
      title: 'Window Wheel',
      tag: 'spoke-core',
      pattern: 'circuit',
      head: 'Every open app is a *slice*.',
      body: 'Multi-window apps fan out into outer subnodes so you glide straight to the exact document or launch a fresh window on release.',
      metric: 'tiny-skia software renderer'
    },
    {
      title: 'Media Hub',
      tag: 'SMTC + MPRIS',
      pattern: 'grid',
      head: 'Music controls sit in the *center*.',
      body: 'Album art, play/pause, skip, progress scrubbing, and scroll-wheel volume work with Spotify, browsers, and system media players.',
      metric: 'Zero extra popup windows'
    },
    {
      title: 'Quick Tools',
      tag: '6 Panels',
      pattern: 'stripes',
      head: 'Six utilities, one *flick* away.',
      body: 'Draggable floating panels for timer, calculator, screen color picker, clipboard history, quick notes, screenshots, and Caffeine.',
      metric: 'Always movable, never modal'
    },
    {
      title: 'Side Dock',
      tag: 'Edge Rail',
      pattern: 'grid',
      head: 'Park windows on the *edge*.',
      body: 'Click the quiet lip on the right side of the monitor to park active windows, pin notes, and keep screenshots ready to pull back.',
      metric: 'Windows layered UI · wlr-layer-shell'
    }
  ];

  for (const card of [INTRO, ...LAYERS]) {
    for (const key of ['title', 'head', 'body', 'metric']) {
      if (card[key]) card[key] = tr(card[key]);
    }
  }

  const N = LAYERS.length;
  const INTERVAL = 5.2;
  const CAM = { tilt: 34, rotation: 40, sway: 4.5, parallax: 2.8 };
  const PLATE = { size: 310, thick: 14, radius: 18, spread: 106, closed: 17, lift: 26 };
  const CELL = 40;
  const GRID = 0.52;
  const PORTS = 3;
  const PACKETS = 3;
  const FONT = "'Archivo Narrow', 'Archivo', system-ui, sans-serif";

  const THEMES = {
    dark: {
      bg: [7, 8, 11, 1],
      plate: [20, 23, 30, 1],
      edge: [6, 7, 10, 1],
      text: [242, 243, 245, 1],
      muted: [242, 243, 245, 0.54],
      acc: [138, 180, 248, 1]
    },
    light: {
      bg: [236, 237, 240, 1],
      plate: [255, 255, 255, 1],
      edge: [188, 193, 202, 1],
      text: [18, 21, 28, 1],
      muted: [18, 21, 28, 0.58],
      acc: [37, 99, 235, 1]
    }
  };

  const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
  const lerp = (a, b, t) => a + (b - a) * t;
  const smooth = (a, b, v) => {
    const t = clamp((v - a) / (b - a), 0, 1);
    return t * t * (3 - 2 * t);
  };
  const mix = (a, b, t) => [0, 1, 2, 3].map((i) => lerp(a[i], b[i], t));
  const css = (c, a = 1) => `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${clamp(c[3] * a, 0, 1).toFixed(3)})`;
  const pad = (n) => (n < 10 ? '0' : '') + n;
  const TAU = Math.PI * 2;
  const RAD = Math.PI / 180;
  const WHITE = [255, 255, 255, 1];

  const spring = (x, v, to, k, c, dt) => {
    const h = dt / 2;
    for (let i = 0; i < 2; i += 1) {
      v += (-k * (x - to) - c * v) * h;
      x += v * h;
    }
    return [x, v];
  };

  const random = (seed) => {
    let t = seed >>> 0;
    return () => {
      t = (t + 0x6D2B79F5) >>> 0;
      let e = t;
      e = Math.imul(e ^ (e >>> 15), e | 1);
      e ^= e + Math.imul(e ^ (e >>> 7), e | 61);
      return ((e ^ (e >>> 14)) >>> 0) / 4294967296;
    };
  };

  const make = (tag, cls, html) => {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (html != null) el.innerHTML = html;
    return el;
  };

  const words = (text) => {
    let idx = 0;
    return text.split(/(\*[^*]+\*)/).filter(Boolean).map((part) => {
      const em = part[0] === '*';
      const inner = em ? part.slice(1, -1) : part;
      return inner.replace(/\S+/g, (w) => `<span class="w"><span class="wi" style="--i:${idx++}">${em ? `<em>${w}</em>` : w}</span></span>`);
    }).join('');
  };

  const items = [INTRO, ...LAYERS].map((c, i) => {
    const tag = i ? 'h3' : 'h2';
    const el = make(
      'div',
      'sf-item',
      `<${tag}>${words(c.head)}</${tag}><p class="fade" style="--d:1">${c.body}</p>${
        c.metric ? `<div class="fade sf-metric mono-narrow" style="--d:2">${c.metric}</div>` : ''
      }`
    );
    el.dataset.state = 'off';
    slot.append(el);
    return el;
  });

  const PAUSE_ICON =
    '<svg class="bars2" width="8" height="8" viewBox="0 0 8 8" aria-hidden="true"><rect x="1" y=".8" width="2" height="6.4" rx=".4" fill="currentColor"/><rect x="5" y=".8" width="2" height="6.4" rx=".4" fill="currentColor"/></svg>' +
    '<svg class="play" width="8" height="8" viewBox="0 0 8 8" aria-hidden="true"><path d="M1.6 .7 L7.2 4 L1.6 7.3 Z" fill="currentColor"/></svg>';

  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const touch = matchMedia('(hover: none)').matches;
  const S = { cycle: -1, hover: null, hoverSrc: '', locked: null, paused: still, reading: false, theme: 'dark', shownItem: -1 };
  const shown = () => S.hover ?? S.locked ?? S.cycle;
  const held = () => S.paused || S.locked != null || S.reading;

  const pauses = [list, document.querySelector('.sf-bars-row')].map((parent) => {
    const b = make('button', 'sf-pause', PAUSE_ICON);
    b.type = 'button';
    b.addEventListener('click', togglePause);
    parent.append(b);
    return b;
  });

  const buildSteps = (ol, html) => LAYERS.map((l, i) => {
    const li = make('li');
    const b = make('button', 'sf-step', html(l, i));
    b.type = 'button';
    b.addEventListener('pointerenter', (e) => e.pointerType === 'mouse' && hover(i, 'list'));
    b.addEventListener('pointerleave', (e) => e.pointerType === 'mouse' && unhover('list'));
    b.addEventListener('focus', () => b.matches(':focus-visible') && hover(i, 'list', false));
    b.addEventListener('blur', () => unhover('list'));
    b.addEventListener('click', () => pin(i));
    b.addEventListener('keydown', (e) => {
      const next = { ArrowDown: (i + 1) % N, ArrowRight: (i + 1) % N, ArrowUp: (i - 1 + N) % N, ArrowLeft: (i - 1 + N) % N, Home: 0, End: N - 1 }[e.key];
      if (e.key === 'Escape') {
        S.locked = null;
        render();
      } else if (next != null) {
        e.preventDefault();
        ol.children[next].firstChild.focus();
      }
    });
    li.append(b);
    ol.append(li);
    return b;
  });

  const rows = buildSteps(
    document.getElementById('stackSteps'),
    (l, i) => `<svg class="sf-bead" width="13" height="13" viewBox="0 0 13 13" aria-hidden="true"><path d="M6.5 1.2 L11.8 6.5 L6.5 11.8 L1.2 6.5 Z"/></svg><span class="n mono-narrow">${pad(i + 1)}</span><span class="t">${l.title}</span>`
  );
  const segs = buildSteps(
    document.getElementById('stackBars'),
    (l) => `<span class="sr">${l.title}</span><span class="sf-bar" aria-hidden="true"></span><span class="sf-bar-fill" aria-hidden="true"></span>`
  );
  const segFills = segs.map((b) => b.querySelector('.sf-bar-fill'));

  function render() {
    const q = shown();
    const item = q + 1;
    if (item !== S.shownItem) {
      items.forEach((el, i) => {
        el.dataset.state = i === item ? 'on' : i === S.shownItem ? 'out' : 'off';
        el.setAttribute('aria-hidden', String(i !== item));
      });
      S.shownItem = item;
    }
    for (const set of [rows, segs]) {
      set.forEach((b, i) => {
        b.classList.toggle('on', i === q);
        b.classList.toggle('past', q >= 0 && i < q);
        b.setAttribute('aria-pressed', String(S.locked === i));
        if (i === q) b.setAttribute('aria-current', 'step');
        else b.removeAttribute('aria-current');
      });
    }
    now.classList.toggle('show', q >= 0);
    now.children[0].textContent = pad(Math.max(0, q) + 1);
    now.children[1].textContent = LAYERS[Math.max(0, q)].title;
    for (const b of pauses) {
      b.setAttribute('aria-pressed', String(held()));
      b.setAttribute('aria-label', held() ? tr('Play architecture tour') : tr('Pause architecture tour'));
    }
  }

  function hover(i, src, reading = true) {
    S.hoverSrc = src;
    S.hover = i;
    if (reading) S.reading = true;
    render();
  }
  function unhover(src) {
    if (S.hoverSrc !== src) return;
    S.hoverSrc = '';
    if (S.hover != null) {
      S.cycle = S.hover;
      A.tour = 0;
    }
    S.hover = null;
    render();
  }
  function pin(i) {
    S.locked = S.locked === i ? null : i;
    S.paused = false;
    S.cycle = i;
    A.tour = 0;
    render();
  }
  function togglePause() {
    if (S.locked != null || S.reading) {
      S.locked = null;
      S.reading = false;
      S.paused = false;
    } else {
      S.paused = !S.paused;
    }
    render();
  }

  modeBtn.addEventListener('pointerdown', (e) => e.stopPropagation());
  modeBtn.addEventListener('click', () => {
    S.theme = S.theme === 'dark' ? 'light' : 'dark';
    root.dataset.theme = S.theme;
    const dark = S.theme === 'dark';
    modeWord.textContent = dark ? tr('Dark') : tr('Light');
    modeBtn.setAttribute('aria-label', dark ? tr('Switch architecture stage to light mode') : tr('Switch architecture stage to dark mode'));
    modeBtn.setAttribute('aria-pressed', String(!dark));
  });
  root.addEventListener('pointerleave', () => {
    S.reading = false;
    render();
  });

  const G = { w: PLATE.size, t: PLATE.thick, r: PLATE.radius };
  const A = {
    e: 0, ev: 0, yaw: 0, yawV: 0, pitch: 0, pitchV: 0, parX: 0, parY: 0, time: 0, tour: 0,
    z: LAYERS.map((_, i) => i * PLATE.closed),
    zv: LAYERS.map(() => 0),
    act: LAYERS.map(() => 0),
    av: LAYERS.map(() => 0),
    over: false, px: 0, py: 0, drag: null, hit: -1, cam: null, zr: null, rest: null, w: 0, h: 0, dpr: 1, last: 0
  };
  let compact = false;
  const pal = JSON.parse(JSON.stringify(THEMES.dark));

  function step(dt, real) {
    A.time += dt;
    const box = root.getBoundingClientRect();
    const vh = window.innerHeight || 800;
    const open = smooth(0.06, 0.58, (vh - box.top) / Math.max(1, Math.min(box.height, vh)));
    [A.e, A.ev] = spring(A.e, A.ev, open, 64, 13.5, dt);
    const ready = smooth(0.2, 0.7, A.e);
    const active = shown();

    for (let i = 0; i < N; i += 1) {
      [A.act[i], A.av[i]] = spring(A.act[i], A.av[i], +(active === N - 1 - i), 170, 24, dt);
      const to = i * lerp(PLATE.closed, PLATE.spread, clamp(A.e, -0.05, 1.12)) + clamp(A.act[i], 0, 1.2) * PLATE.lift * ready;
      const k = 240 - (i / (N - 1)) * 110;
      [A.z[i], A.zv[i]] = spring(A.z[i], A.zv[i], to, k, 2 * Math.sqrt(k) * 0.82, dt);
      if (i && A.z[i] < A.z[i - 1] + G.t + 1) {
        A.z[i] = A.z[i - 1] + G.t + 1;
        A.zv[i] = Math.max(A.zv[i], A.zv[i - 1]);
      }
    }

    if (!A.drag) {
      [A.yaw, A.yawV] = spring(A.yaw, A.yawV, 0, 26, 8.5, dt);
      [A.pitch, A.pitchV] = spring(A.pitch, A.pitchV, 0, 26, 8.5, dt);
    }

    const ease = Math.min(1, dt * 3.5);
    const par = still ? 0 : CAM.parallax;
    A.parX += ((A.over ? A.px * par : 0) - A.parX) * ease;
    A.parY += ((A.over ? A.py * par * 0.6 : 0) - A.parY) * ease;

    const running = S.hover == null && !held() && A.e > 0.55;
    if (running && (A.tour += real) >= INTERVAL) {
      A.tour = 0;
      S.cycle = S.cycle + 1 > N - 1 ? -1 : S.cycle + 1;
      render();
    }

    const q = shown();
    const part = q === S.cycle && !S.reading ? clamp(A.tour / INTERVAL, 0, 1) : 1;
    const len = q < 0 ? 20 * part : 20 + q * 32 + part * (q < N - 1 ? 32 : 20);
    fill.style.transition = running ? 'none' : 'transform 420ms cubic-bezier(.22,1,.36,1)';
    fill.style.transform = `scaleY(${clamp(len / 168, 0, 1).toFixed(4)})`;

    segFills.forEach((el, i) => {
      el.style.transform = `scaleX(${(i === q ? part : +(i < q)).toFixed(4)})`;
      el.style.opacity = i === q ? '1' : '0';
    });

    const target = THEMES[S.theme];
    for (const k in pal) {
      for (let i = 0; i < 4; i += 1) {
        const d = target[k][i] - pal[k][i];
        pal[k][i] = Math.abs(d) < (i === 3 ? 0.002 : 0.4) ? target[k][i] : pal[k][i] + d * 0.16;
      }
    }
  }

  const project = (c, x, y, z) => ({
    x: c.cx + (x * c.ct - y * c.st) * c.s,
    y: c.cy - ((x * c.st + y * c.ct) * c.sp + z * c.cp) * c.s
  });
  const unproject = (c, px, py, z) => {
    const u = (px - c.cx) / c.s;
    const v = ((c.cy - py) / c.s - z * c.cp) / c.sp;
    return { x: u * c.ct + v * c.st, y: -u * c.st + v * c.ct };
  };
  const onPlane = (c, z, flip, dx = 0) => {
    const a = c.s * c.dpr;
    const f = flip ? -1 : 1;
    ctx.setTransform(c.ct * a, -c.st * c.sp * a, -c.st * a * f, -c.ct * c.sp * a * f, c.cx * c.dpr + dx, (c.cy - z * c.cp * c.s) * c.dpr);
  };
  const onScreen = (c) => ctx.setTransform(c.dpr, 0, 0, c.dpr, 0, 0);
  const rounded = (x, y, w, h, r) => {
    const rr = Math.max(0, Math.min(r, w / 2, h / 2));
    ctx.moveTo(x + rr, y);
    ctx.arcTo(x + w, y, x + w, y + h, rr);
    ctx.arcTo(x + w, y + h, x, y + h, rr);
    ctx.arcTo(x, y + h, x, y, rr);
    ctx.arcTo(x, y, x + w, y, rr);
    ctx.closePath();
  };
  const platePath = () => { ctx.beginPath(); rounded(-G.w / 2, -G.w / 2, G.w, G.w, G.r); };
  const hairline = (c, color) => { onScreen(c); ctx.lineWidth = 1; ctx.strokeStyle = color; ctx.stroke(); };

  function shadow(c, z, size, color, blur) {
    ctx.save();
    onPlane(c, z, false, 3e4);
    ctx.beginPath();
    rounded(-size / 2, -size / 2, size, size, G.r);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.shadowColor = color;
    ctx.shadowBlur = Math.max(0, blur) * c.dpr;
    ctx.shadowOffsetX = -3e4;
    ctx.fillStyle = '#000';
    ctx.fill();
    ctx.restore();
  }

  const circuit = (() => {
    const rnd = random(2 * 7919 + 19);
    const g = G.w / 22;
    const lim = G.w / 2 - g * 1.5;
    const snap = (v) => Math.round(v / g) * g;
    const traces = [];
    const pads = [];
    const chips = [];
    for (let i = 0; i < 3; i += 1) {
      const w = g * (4 + Math.floor(rnd() * 4));
      const h = g * (3 + Math.floor(rnd() * 3));
      chips.push([snap(-lim + rnd() * (2 * lim - w)), snap(-lim + rnd() * (2 * lim - h)), w, h]);
    }
    const dir = [[1, 0], [0, 1], [-1, 0], [0, -1]];
    const out = (x, y) => Math.abs(x) > lim || Math.abs(y) > lim;
    for (let i = 0; i < 16; i += 1) {
      let x = snap(-lim + rnd() * 2 * lim);
      let y = snap(-lim + rnd() * 2 * lim);
      let d = Math.floor(rnd() * 4);
      const line = [[x, y]];
      for (let j = 0; j < 3; j += 1) {
        const len = g * (2 + Math.floor(rnd() * 5));
        let nx = x + dir[d][0] * len;
        let ny = y + dir[d][1] * len;
        if (out(nx, ny)) break;
        line.push([x = nx, y = ny]);
        const turn = (d + (rnd() < 0.5 ? 1 : 3)) % 4;
        nx = x + (dir[d][0] + dir[turn][0]) * g;
        ny = y + (dir[d][1] + dir[turn][1]) * g;
        if (out(nx, ny)) break;
        line.push([x = nx, y = ny]);
        d = turn;
      }
      if (line.length > 1) {
        traces.push(line);
        pads.push(line[0], [x, y]);
      }
    }
    return { g, traces, pads, chips };
  })();

  function drawPattern(c, z, kind, color) {
    const h = G.w / 2;
    onPlane(c, z);
    ctx.beginPath();
    if (kind === 'dots') {
      const s = G.w / 20;
      const r = G.w * 0.0045;
      for (let x = -h + s; x < h - 0.5; x += s) {
        for (let y = -h + s; y < h - 0.5; y += s) {
          ctx.moveTo(x + r, y);
          ctx.arc(x, y, r, 0, TAU);
        }
      }
      ctx.fillStyle = color;
      ctx.fill();
    } else if (kind === 'circuit') {
      for (const t of circuit.traces) t.forEach((p, i) => (i ? ctx.lineTo(...p) : ctx.moveTo(...p)));
      for (const p of circuit.chips) rounded(...p, circuit.g * 0.45);
      ctx.lineJoin = 'round';
      hairline(c, color);
      onPlane(c, z);
      ctx.beginPath();
      const r = circuit.g * 0.3;
      for (const [x, y] of circuit.pads) {
        ctx.moveTo(x + r, y);
        ctx.arc(x, y, r, 0, TAU);
      }
      ctx.fillStyle = color;
      ctx.fill();
    } else {
      if (kind === 'stripes') {
        for (let x = -h - G.w; x < h; x += G.w / 26) {
          ctx.moveTo(x, -h);
          ctx.lineTo(x + G.w, h);
        }
      } else {
        for (let v = -h + G.w / 12; v < h - 0.5; v += G.w / 12) {
          ctx.moveTo(v, -h);
          ctx.lineTo(v, h);
          ctx.moveTo(-h, v);
          ctx.lineTo(h, v);
        }
      }
      hairline(c, color);
    }
  }

  const ports = Array.from({ length: PORTS }, (_, i) => {
    const a = i * 2.39996 + 0.9;
    const r = (0.13 + 0.17 * (i / (PORTS - 1))) * G.w;
    return { x: Math.cos(a) * r, y: Math.sin(a) * r, seed: (i * 0.618034) % 1 };
  });

  const sparks = new Map();
  function sparkImg(color, hot) {
    const rgb = color.slice(0, 3).map(Math.round).join();
    const key = rgb + hot;
    if (sparks.has(key)) return sparks.get(key);
    const s = document.createElement('canvas');
    s.width = 64;
    s.height = 64;
    const x = s.getContext('2d');
    const g = x.createRadialGradient(32, 32, 0, 32, 32, 32);
    g.addColorStop(0, hot ? '#fff' : `rgba(${rgb},1)`);
    g.addColorStop(0.16, `rgba(${rgb},0.92)`);
    g.addColorStop(0.4, `rgba(${rgb},0.28)`);
    g.addColorStop(1, `rgba(${rgb},0)`);
    x.fillStyle = g;
    x.fillRect(0, 0, 64, 64);
    sparks.set(key, s);
    return s;
  }

  function drawFloor(c, z, zr, light) {
    const { w, h } = A;
    const lim = Math.hypot(G.w, G.w) * 10;
    const pts = [[0, 0], [w, 0], [0, h], [w, h]].map((p) => unproject(c, ...p, z));
    const lo = (k) => Math.max(-lim, Math.floor(Math.min(...pts.map((p) => p[k])) / CELL) * CELL);
    const hi = (k) => Math.min(lim, Math.ceil(Math.max(...pts.map((p) => p[k])) / CELL) * CELL);
    const x0 = lo('x');
    const x1 = hi('x');
    const y0 = lo('y');
    const y1 = hi('y');
    const o = project(c, 0, 0, z);
    const far = Math.max(1, ...[[0, 0], [w, 0], [0, h], [w, h]].map((p) => Math.hypot(p[0] - o.x, p[1] - o.y)));
    const alpha = 0.06 + (light ? 0.24 : 0.28) * GRID;
    const ink = (k) => {
      const g = ctx.createRadialGradient(o.x, o.y, 0, o.x, o.y, far);
      g.addColorStop(0, css(pal.text, Math.min(1, alpha * k)));
      g.addColorStop(0.35, css(pal.text, Math.min(1, alpha * k * 0.72)));
      g.addColorStop(1, css(pal.text, Math.min(1, alpha * k * 0.25)));
      return g;
    };

    onPlane(c, z);
    ctx.beginPath();
    for (let x = x0; x <= x1 + 0.5; x += CELL) { ctx.moveTo(x, y0); ctx.lineTo(x, y1); }
    for (let y = y0; y <= y1 + 0.5; y += CELL) { ctx.moveTo(x0, y); ctx.lineTo(x1, y); }
    hairline(c, ink(1));

    onPlane(c, z);
    platePath();
    ctx.setLineDash([3, 5]);
    hairline(c, css(pal.text, Math.min(1, alpha * 1.45)));
    ctx.setLineDash([]);

    const inner = (n) => (compact ? clamp(n * 0.2, 40, 110) : clamp(n * 0.2, 56, 160));
    const fade = compact ? { l: 0, r: 0, t: inner(h), b: inner(h) } : { l: inner(w), r: 36, t: 36, b: 36 };
    const wipe = (size, a, b, horizontal) => {
      const sa = clamp(a, 0, size * 0.45) / size;
      const sb = clamp(b, 0, size * 0.45) / size;
      if (sa + sb <= 0) return;
      const g = horizontal ? ctx.createLinearGradient(0, 0, size, 0) : ctx.createLinearGradient(0, 0, 0, size);
      g.addColorStop(0, sa ? 'rgba(0,0,0,0)' : '#000');
      if (sa) { g.addColorStop(sa * 0.45, 'rgba(0,0,0,.32)'); g.addColorStop(sa, '#000'); }
      if (sb) { g.addColorStop(1 - sb, '#000'); g.addColorStop(1 - sb * 0.45, 'rgba(0,0,0,.32)'); }
      g.addColorStop(1, sb ? 'rgba(0,0,0,0)' : '#000');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, w, h);
    };
    ctx.save();
    onScreen(c);
    ctx.globalCompositeOperation = 'destination-in';
    wipe(w, fade.l, fade.r, true);
    wipe(h, fade.t, fade.b, false);
    ctx.restore();
    shadow(c, z, G.w * 0.9, light ? 'rgba(26,28,44,.18)' : 'rgba(0,0,0,.75)', 14 + (zr[0] - G.t - z) * c.s * 0.3);
  }

  function draw() {
    const { w, h, dpr } = A;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (w < 4 || h < 4) return;

    const light = S.theme === 'light';
    const half = G.w / 2;
    const diag = Math.hypot(G.w, G.w);
    const inset = compact ? { l: 20, t: 0, r: 20, b: 0 } : { l: 24, t: 64, r: 64, b: 64 };
    const iw = Math.max(40, w - inset.l - inset.r);
    const ih = Math.max(40, h - inset.t - inset.b);
    const m = clamp(iw * 0.04, 12, 34);
    const fw = Math.max(40, iw - m * 2);
    const fh = Math.max(40, ih - m * 2);
    const sway = still ? 0 : CAM.sway;
    const tilt = clamp(CAM.tilt + A.pitch + A.parY + Math.sin(A.time * 0.27) * sway * 0.22, 8, 82) * RAD;
    const turn = (CAM.rotation + A.yaw + A.parX + Math.sin(A.time * 0.33) * sway) * RAD;
    const tall = (N - 1) * PLATE.spread + G.t + PLATE.lift;

    const c = (A.cam = {
      ct: Math.cos(turn),
      st: Math.sin(turn),
      sp: Math.sin(tilt),
      cp: Math.cos(tilt),
      dpr,
      s: Math.max(0.05, Math.min(fw / diag, fh / (diag * Math.sin(CAM.tilt * RAD) + tall * Math.cos(CAM.tilt * RAD)))),
      cx: inset.l + m + fw / 2,
      cy: inset.t + ih / 2
    });

    const mid = (A.z[0] - G.t + A.z[N - 1]) / 2;
    const ready = smooth(0.2, 0.7, A.e);
    const zr = (A.zr = A.z.map((z) => z - mid));
    A.rest = zr.map((z, i) => z - clamp(A.act[i], 0, 1.2) * PLATE.lift * ready);

    drawFloor(c, -((N - 1) * PLATE.spread + G.t) / 2 - G.t - diag * 0.16, zr, light);

    const lx = -c.ct * half;
    const ly = c.st * half;
    const dim = smooth(0.25, 0.7, A.e) * 0.88;
    const acc = pal.acc;

    for (let i = 0; i < N; i += 1) {
      const layer = LAYERS[N - 1 - i];
      const num = N - i;
      const z = zr[i];
      const on = A.act[i];
      const haze = dim * (1 - clamp(on, 0, 1)) * 0.42;
      const tone = (col) => (haze > 0.001 ? mix(col, pal.bg, haze) : col);

      const rim = mix(light ? mix(pal.edge, WHITE, 0.55) : mix(pal.edge, pal.text, 0.18), acc, 0.5 * on);
      onPlane(c, z);
      const side = ctx.createLinearGradient(lx, ly, -lx, -ly);
      side.addColorStop(0, css(tone(rim)));
      side.addColorStop(0.5, css(tone(mix(rim, pal.edge, 0.65))));
      side.addColorStop(1, css(tone(pal.edge)));
      ctx.fillStyle = side;

      const slices = clamp(Math.ceil((G.t * c.cp * c.s) / 0.75), 2, 28);
      for (let k = slices; k >= 1; k -= 1) {
        onPlane(c, z - (G.t * k) / slices);
        platePath();
        ctx.fill();
      }

      onPlane(c, z);
      platePath();
      const face = ctx.createLinearGradient(lx, ly, -lx, -ly);
      face.addColorStop(0, css(tone(mix(light ? WHITE : mix(pal.plate, pal.text, 0.08), acc, 0.08 * on))));
      face.addColorStop(0.55, css(tone(pal.plate)));
      face.addColorStop(1, css(tone(mix(pal.plate, pal.edge, light ? 0.16 : 0.42))));
      ctx.fillStyle = face;
      ctx.fill();

      ctx.save();
      ctx.clip();
      if (on > 0.005) { ctx.fillStyle = css(acc, 0.05 * on); ctx.fill(); }
      if (i < N - 1) {
        const gap = zr[i + 1] - G.t - z;
        const near = clamp(1 - gap / (diag * 0.6), 0, 1);
        if (near > 0.01) shadow(c, z, G.w * 0.94, light ? `rgba(26,28,44,${0.12 * near})` : `rgba(0,0,0,${0.38 * near})`, 6 + gap * c.s * 0.4);
      }
      drawPattern(c, z, layer.pattern, css(tone(mix(pal.text, acc, 0.25 + 0.75 * on)), (light ? 0.15 : 0.12) + 0.28 * on));
      if (on > 0.02) {
        const y = lerp(half, -half, still ? 0.5 : (A.time * 0.36) % 1.5 - 0.25);
        const len = G.w * 0.16;
        onPlane(c, z);
        const g = ctx.createLinearGradient(0, y + len, 0, y);
        g.addColorStop(0, css(acc, 0));
        g.addColorStop(0.88, css(acc, (light ? 0.14 : 0.18) * on));
        g.addColorStop(1, css(acc, 0));
        ctx.fillStyle = g;
        ctx.fillRect(-half, y, G.w, len);
      }
      onPlane(c, z, true);
      ctx.textBaseline = 'alphabetic';
      ctx.textAlign = 'left';
      ctx.font = `600 ${(G.w * 0.042).toFixed(2)}px ${FONT}`;
      ctx.fillStyle = css(tone(mix(pal.muted, acc, on)), light ? 1 : 0.95);
      ctx.fillText(`${pad(num)}  ${layer.tag}`, -half + G.w * 0.065, half - G.w * 0.07);
      ctx.textAlign = 'right';
      ctx.font = `600 ${(G.w * 0.155).toFixed(2)}px ${FONT}`;
      ctx.fillStyle = css(tone(pal.text), (light ? 0.07 : 0.05) + 0.08 * on);
      ctx.fillText(pad(num), half - G.w * 0.06, -half + G.w * 0.2);
      ctx.restore();

      const pSize = G.w * 0.044;
      for (const t of ports) {
        onPlane(c, z);
        ctx.beginPath();
        rounded(t.x - pSize / 2, t.y - pSize / 2, pSize, pSize, pSize * 0.22);
        ctx.fillStyle = css(tone(mix(pal.plate, pal.edge, 0.55)));
        ctx.fill();
        hairline(c, css(tone(acc), 0.28 + 0.6 * on));
      }

      onPlane(c, z);
      platePath();
      hairline(c, css(tone(light ? mix(pal.edge, pal.text, 0.12) : mix(pal.text, pal.plate, 0.78))));
      if (on > 0.01) {
        ctx.save();
        ctx.strokeStyle = css(acc, 0.88 * on);
        ctx.lineWidth = 1.35;
        ctx.stroke();
        ctx.restore();
      }

      if (i === N - 1) continue;
      const top = zr[i + 1] - G.t;
      if (top - z <= 4) continue;
      const vis = smooth(0.12, 0.55, A.e);
      const amt = 0.45 + 0.55 * Math.max(clamp(on, 0, 1), clamp(A.act[i + 1], 0, 1));
      onScreen(c);
      for (const t of ports) {
        const a = project(c, t.x, t.y, z);
        const b = project(c, t.x, t.y, top);
        const g = ctx.createLinearGradient(a.x, a.y, b.x, b.y);
        g.addColorStop(0, css(acc, 0.06 * vis));
        g.addColorStop(0.5, css(acc, 0.46 * vis * amt));
        g.addColorStop(1, css(acc, 0.06 * vis));
        ctx.strokeStyle = g;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();

        if (vis < 0.01) continue;
        const img = sparkImg(acc, !light);
        const size = (light ? 14 : 20) * (0.75 + 0.32 * amt);
        ctx.globalCompositeOperation = light ? 'source-over' : 'lighter';
        for (let k = 0; k < PACKETS; k += 1) {
          const f = (A.time * (still ? 0.25 : 0.9) * 0.42 + k / PACKETS + t.seed + i * 0.173) % 1;
          const glow = Math.sin(Math.PI * f) * vis * amt;
          for (let j = 0; j < 2; j += 1) {
            const q = clamp(f - j * 0.05, 0, 1);
            const d = size * (1 - j * 0.22);
            ctx.globalAlpha = glow * (1 - j * 0.36);
            ctx.drawImage(img, lerp(a.x, b.x, q) - d / 2, lerp(a.y, b.y, q) - d / 2, d, d);
          }
        }
        ctx.globalAlpha = 1;
        ctx.globalCompositeOperation = 'source-over';
      }
    }
    canvas.classList.add('ready');
  }

  const point = (e) => {
    const r = stage.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top, w: r.width, h: r.height };
  };

  function pick(x, y, keep = -1) {
    if (!A.cam) return -1;
    const inside = (z) => {
      const p = unproject(A.cam, x, y, z);
      return Math.abs(p.x) <= G.w / 2 && Math.abs(p.y) <= G.w / 2;
    };
    for (let i = N - 1; i >= 0; i -= 1) {
      const l = N - 1 - i;
      if (inside(A.zr[i]) || inside(A.zr[i] - G.t) || (l === keep && (inside(A.rest[i]) || inside(A.rest[i] - G.t)))) return l;
    }
    return -1;
  }

  stage.addEventListener('pointermove', (e) => {
    const p = point(e);
    const d = A.drag;
    A.over = true;
    A.px = (p.x / Math.max(1, p.w)) * 2 - 1;
    A.py = (p.y / Math.max(1, p.h)) * 2 - 1;
    if (d) {
      const dx = p.x - d.x;
      const dy = p.y - d.y;
      d.moved = Math.max(d.moved, Math.abs(dx) + Math.abs(dy));
      if (d.moved > 4) {
        const t = performance.now();
        const dt = Math.max(1, t - d.t) / 1000;
        const yaw = d.yaw + dx * 0.32;
        const pitch = e.pointerType === 'mouse' ? clamp(d.pitch + dy * 0.14, -16, 22) : A.pitch;
        d.vx = lerp(d.vx, (yaw - A.yaw) / dt, 0.5);
        d.vy = lerp(d.vy, (pitch - A.pitch) / dt, 0.5);
        d.t = t;
        A.yaw = yaw;
        A.pitch = pitch;
        A.yawV = 0;
        A.pitchV = 0;
        stage.style.cursor = 'grabbing';
      }
      return;
    }
    const hit = pick(p.x, p.y, A.hit);
    if (hit !== A.hit) {
      A.hit = hit;
      if (e.pointerType === 'mouse') (hit >= 0 ? hover(hit, 'stage') : unhover('stage'));
    }
    stage.style.cursor = hit >= 0 ? 'pointer' : 'grab';
  });

  stage.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    const p = point(e);
    A.drag = { x: p.x, y: p.y, yaw: A.yaw, pitch: A.pitch, moved: 0, t: performance.now(), vx: 0, vy: 0, hit: pick(p.x, p.y, e.pointerType === 'mouse' ? A.hit : -1) };
    try { stage.setPointerCapture(e.pointerId); } catch (err) { void err; }
  });

  const release = (e) => {
    const d = A.drag;
    if (!d) return;
    A.drag = null;
    if (d.moved < 6) {
      if (e.type === 'pointerup') {
        if (d.hit >= 0) pin(d.hit);
        else { S.locked = null; render(); }
      }
    } else {
      A.yawV = clamp(d.vx, -400, 400);
      A.pitchV = clamp(d.vy, -180, 180);
    }
    stage.style.cursor = 'grab';
  };
  stage.addEventListener('pointerup', release);
  stage.addEventListener('pointercancel', release);
  stage.addEventListener('pointerleave', () => { A.over = false; A.hit = -1; unhover('stage'); });

  function layout() {
    const w = root.offsetWidth;
    compact = w < 900;
    root.classList.toggle('compact', compact);
    root.style.setProperty('--stage-h', `${Math.round(clamp(w * 0.96, 330, 520))}px`);
    const k = compact ? 0.66 : clamp(((w - 160) * 0.4) / 420, 0.72, 1);
    root.style.setProperty('--head', `${Math.round(52 * k * 10) / 10}px`);
    if (!compact) {
      root.style.setProperty('--slot-h', `${slot.offsetHeight}px`);
      root.style.setProperty('--list-h', `${list.offsetHeight}px`);
    }
    const sw = stage.offsetWidth;
    const sh = stage.offsetHeight;
    const dpr = Math.min(touch ? 1.75 : 2, window.devicePixelRatio || 1);
    if (sw !== A.w || sh !== A.h || dpr !== A.dpr) {
      A.w = sw;
      A.h = sh;
      A.dpr = dpr;
      canvas.width = Math.max(1, Math.round(sw * dpr));
      canvas.height = Math.max(1, Math.round(sh * dpr));
      draw();
    }
  }

  let raf = 0;
  const frame = (t) => {
    const dt = A.last ? Math.max(0, (t - A.last) / 1000) : 1 / 60;
    A.last = t;
    step(Math.min(1 / 30, dt), Math.min(0.25, dt));
    draw();
    raf = requestAnimationFrame(frame);
  };

  render();
  layout();

  let queued = 0;
  const relayout = () => {
    queued ||= requestAnimationFrame(() => { queued = 0; layout(); });
  };
  const ro = new ResizeObserver(relayout);
  [root, stage, slot, list].forEach((el) => ro.observe(el));
  window.addEventListener('resize', relayout);

  new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting && !raf) {
      A.last = 0;
      raf = requestAnimationFrame(frame);
    } else if (!entry.isIntersecting && raf) {
      cancelAnimationFrame(raf);
      raf = 0;
    }
  }, { rootMargin: '220px 0px' }).observe(root);
})();
