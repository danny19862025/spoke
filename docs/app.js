(() => {
  'use strict';

  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (!reducedMotion) document.documentElement.classList.add('js-reveal');

  /* ---------- Mobile Nav ---------- */
  const navToggle = document.getElementById('navToggle');
  const mobileNav = document.getElementById('mobileNav');
  if (navToggle && mobileNav) {
    navToggle.addEventListener('click', () => {
      const open = navToggle.getAttribute('aria-expanded') === 'true';
      navToggle.setAttribute('aria-expanded', String(!open));
      mobileNav.hidden = open;
    });
    mobileNav.querySelectorAll('a').forEach((link) => {
      link.addEventListener('click', () => {
        navToggle.setAttribute('aria-expanded', 'false');
        mobileNav.hidden = true;
      });
    });
  }

  /* ---------- Scroll Reveal & Masked Headings ---------- */
  document.querySelectorAll('[data-reveal-words]').forEach((el) => {
    const text = el.textContent || '';
    const tokens = text.trim().split(/\s+/);
    el.innerHTML = tokens.map((word, idx) => (
      `<span class="rw"><span class="rwi" style="--wi:${idx}">${word}</span></span>`
    )).join(' ');
  });

  const assignStagger = (container) => {
    Array.from(container.children).forEach((child, idx) => {
      child.style.setProperty('--idx', String(idx));
    });
  };
  document.querySelectorAll('.reveal-stagger').forEach(assignStagger);

  const revealNodes = document.querySelectorAll('.reveal');
  if (!reducedMotion && 'IntersectionObserver' in window) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          if (entry.target.classList.contains('reveal-stagger')) assignStagger(entry.target);
          entry.target.classList.add('in');
          io.unobserve(entry.target);
        }
      });
    }, { threshold: 0.12, rootMargin: '0px 0px -8% 0px' });

    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        document.documentElement.classList.add('nav-ready');
        revealNodes.forEach((el) => io.observe(el));
      });
    });
  } else {
    document.documentElement.classList.add('nav-ready');
    revealNodes.forEach((el) => el.classList.add('in'));
  }

  /* ---------- Hero Interactive Radial Wheel & Mode Chips ---------- */
  const SLICES = [
    { name: 'Edge', count: 3, sub: ['Edge 1', 'Edge 2', 'Edge 3'] },
    { name: 'Files', count: 2, sub: ['Projects', 'Downloads'] },
    { name: 'Notes', count: 1, sub: [] },
    { name: 'Terminal', count: 1, sub: [] },
    { name: 'Caffeine', count: 0, sub: [] },
    { name: 'Tools', count: 0, sub: [] }
  ];

  const TRACKS = ['Night Drive', 'Quiet Pulse', 'Carbon Loop'];
  let activeSlice = 0;
  let activeWin = 'Edge 2';
  let trackIndex = 0;
  let playing = true;
  let volume = 72;

  const heroSlicesEl = document.getElementById('heroSlices');
  const heroSubnodesEl = document.getElementById('heroSubnodes');
  const heroReadout = document.getElementById('heroReadout');
  const heroReadoutSub = document.getElementById('heroReadoutSub');
  const heroWheel = document.getElementById('heroWheel');
  const heroHub = document.getElementById('heroHub');
  const heroDockCard = document.getElementById('heroDockCard');
  const heroVolArc = document.getElementById('heroVolArc');
  const heroVolLabel = document.getElementById('heroVolLabel');
  const heroTrackEl = document.getElementById('heroTrack');
  const heroPlayBtn = document.getElementById('heroPlay');
  const heroPrevBtn = document.getElementById('heroPrev');
  const heroNextBtn = document.getElementById('heroNext');

  const polar = (cx, cy, r, deg) => {
    const rad = (deg * Math.PI) / 180;
    return [cx + r * Math.cos(rad), cy + r * Math.sin(rad)];
  };

  const wedgePath = (cx, cy, rIn, rOut, a0, a1) => {
    const [x0, y0] = polar(cx, cy, rOut, a0);
    const [x1, y1] = polar(cx, cy, rOut, a1);
    const [x2, y2] = polar(cx, cy, rIn, a1);
    const [x3, y3] = polar(cx, cy, rIn, a0);
    return `M ${x0.toFixed(1)} ${y0.toFixed(1)} A ${rOut} ${rOut} 0 0 1 ${x1.toFixed(1)} ${y1.toFixed(1)} L ${x2.toFixed(1)} ${y2.toFixed(1)} A ${rIn} ${rIn} 0 0 0 ${x3.toFixed(1)} ${y3.toFixed(1)} Z`;
  };

  const arcPath = (cx, cy, r, a0, a1) => {
    const [x0, y0] = polar(cx, cy, r, a0);
    const [x1, y1] = polar(cx, cy, r, a1);
    return `M ${x0.toFixed(1)} ${y0.toFixed(1)} A ${r} ${r} 0 0 1 ${x1.toFixed(1)} ${y1.toFixed(1)}`;
  };

  function updateReadout() {
    const item = SLICES[activeSlice];
    if (!heroReadout || !heroReadoutSub) return;
    if (item.count > 1) {
      heroReadout.textContent = `${item.name} · ${item.count} windows`;
      heroReadoutSub.textContent = `Release to focus ${activeWin}`;
    } else if (item.count === 1) {
      heroReadout.textContent = `${item.name} · 1 window`;
      heroReadoutSub.textContent = `Release to switch to ${item.name}`;
    } else {
      heroReadout.textContent = item.name;
      heroReadoutSub.textContent = item.name === 'Tools' ? 'Open Quick Tools & Settings' : 'Toggle screen-awake Caffeine';
    }
  }

  function renderSubnodes() {
    if (!heroSubnodesEl) return;
    const subs = SLICES[activeSlice].sub;
    if (!subs.length) {
      heroSubnodesEl.classList.add('hidden');
      return;
    }
    heroSubnodesEl.classList.remove('hidden');
    if (!subs.includes(activeWin)) activeWin = subs[0];
    heroSubnodesEl.innerHTML = subs.map((label) => (
      `<button type="button" class="subnode${label === activeWin ? ' active' : ''}" data-win="${label}">${label}</button>`
    )).join('');
    heroSubnodesEl.querySelectorAll('.subnode').forEach((btn) => {
      btn.addEventListener('click', () => {
        activeWin = btn.dataset.win || activeWin;
        renderSubnodes();
        updateReadout();
      });
    });
  }

  function renderHeroWheel() {
    if (!heroSlicesEl) return;
    const stepDeg = 360 / SLICES.length;
    const startOffset = -120;
    const parts = [];

    SLICES.forEach((slice, idx) => {
      const a0 = startOffset + idx * stepDeg;
      const a1 = a0 + stepDeg;
      const mid = (a0 + a1) / 2;
      const [lx, ly] = polar(160, 160, 114, mid);
      const [dx0, dy0] = polar(160, 160, 74, a0);
      const [dx1, dy1] = polar(160, 160, 152, a0);
      const isAct = idx === activeSlice;

      parts.push(
        `<path class="wheel-slice${isAct ? ' active' : ''}" data-slice="${idx}" d="${wedgePath(160, 160, 72, 154, a0, a1)}"/>`,
        `<path class="wheel-slice-arc${isAct ? ' active' : ''}" d="${arcPath(160, 160, 150, a0 + 4, a1 - 4)}"/>`,
        `<line class="wheel-divider" x1="${dx0.toFixed(1)}" y1="${dy0.toFixed(1)}" x2="${dx1.toFixed(1)}" y2="${dy1.toFixed(1)}"/>`,
        `<text class="wheel-slice-label" x="${lx.toFixed(1)}" y="${(ly + 3).toFixed(1)}">${slice.name}</text>`,
        slice.count > 0
          ? `<circle cx="${(lx - 9).toFixed(1)}" cy="${(ly + 14).toFixed(1)}" r="2.6" fill="#4ADE80"/>` +
            `<text class="wheel-slice-count" x="${(lx + 4).toFixed(1)}" y="${(ly + 17).toFixed(1)}">${slice.count}</text>`
          : ''
      );
    });

    heroSlicesEl.innerHTML = parts.join('');
    heroSlicesEl.querySelectorAll('.wheel-slice').forEach((el) => {
      const select = () => {
        activeSlice = Number(el.dataset.slice);
        renderHeroWheel();
        renderSubnodes();
        updateReadout();
      };
      el.addEventListener('pointerenter', select);
      el.addEventListener('click', select);
    });
  }

  function updateVolume(delta) {
    volume = Math.max(0, Math.min(100, volume + delta));
    const circumference = 2 * Math.PI * 72;
    if (heroVolArc) heroVolArc.style.strokeDashoffset = (circumference * (1 - volume / 100)).toFixed(1);
    if (heroVolLabel) heroVolLabel.textContent = `${volume}%`;
  }

  if (heroWheel) {
    heroWheel.addEventListener('wheel', (e) => {
      e.preventDefault();
      updateVolume(e.deltaY < 0 ? 4 : -4);
    }, { passive: false });
  }

  if (heroPlayBtn) {
    heroPlayBtn.addEventListener('click', () => {
      playing = !playing;
      heroPlayBtn.setAttribute('aria-pressed', String(playing));
    });
  }
  if (heroPrevBtn) {
    heroPrevBtn.addEventListener('click', () => {
      trackIndex = (trackIndex - 1 + TRACKS.length) % TRACKS.length;
      if (heroTrackEl) heroTrackEl.textContent = TRACKS[trackIndex];
    });
  }
  if (heroNextBtn) {
    heroNextBtn.addEventListener('click', () => {
      trackIndex = (trackIndex + 1) % TRACKS.length;
      if (heroTrackEl) heroTrackEl.textContent = TRACKS[trackIndex];
    });
  }

  renderHeroWheel();
  renderSubnodes();
  updateReadout();
  updateVolume(0);

  /* Hero mode chips + subtle pointer tilt */
  const heroChips = document.querySelectorAll('#heroChips .chip');
  const heroWorld = document.getElementById('heroWorld');
  const heroScene = document.getElementById('heroScene');

  const setHeroMode = (mode) => {
    heroChips.forEach((chip) => {
      const on = chip.dataset.mode === mode;
      chip.classList.toggle('active', on);
      chip.setAttribute('aria-selected', String(on));
    });
    if (heroHub) heroHub.classList.toggle('highlight', mode === 'media');
    if (heroDockCard) heroDockCard.classList.toggle('highlight', mode === 'dock');
    if (mode === 'wheel' && heroReadoutSub) updateReadout();
    if (mode === 'media' && heroReadout && heroReadoutSub) {
      heroReadout.textContent = `${TRACKS[trackIndex]} · ${volume}%`;
      heroReadoutSub.textContent = 'Scroll wheel for volume, Space to pause';
    }
    if (mode === 'dock' && heroReadout && heroReadoutSub) {
      heroReadout.textContent = 'Side dock · 4 parked items';
      heroReadoutSub.textContent = 'Click right-edge lip to pull windows back';
    }
  };

  heroChips.forEach((chip) => {
    chip.addEventListener('click', () => setHeroMode(chip.dataset.mode || 'wheel'));
  });

  if (heroScene && heroWorld && !reducedMotion) {
    heroScene.addEventListener('pointermove', (e) => {
      if (e.pointerType !== 'mouse') return;
      const r = heroScene.getBoundingClientRect();
      const nx = ((e.clientX - r.left) / r.width) * 2 - 1;
      const ny = ((e.clientY - r.top) / r.height) * 2 - 1;
      heroWorld.style.setProperty('--rx', `${(-11 - ny * 4).toFixed(2)}deg`);
      heroWorld.style.setProperty('--ry', `${(-12 + nx * 6).toFixed(2)}deg`);
    });
    heroScene.addEventListener('pointerleave', () => {
      heroWorld.style.setProperty('--rx', '-11deg');
      heroWorld.style.setProperty('--ry', '-12deg');
    });
  }

  /* ---------- Workspace Sliding Carousel (01-04) ---------- */
  const wsViewport = document.getElementById('wsViewport');
  const wsTrack = document.getElementById('wsTrack');
  const wsTabs = Array.from(document.querySelectorAll('#wsTabs .ws-tab'));
  const wsSlides = Array.from(document.querySelectorAll('#wsTrack .ws-slide'));
  const wsIndicator = document.getElementById('wsIndicator');
  const wsCounter = document.getElementById('wsCounter');
  const wsPrev = document.getElementById('wsPrev');
  const wsNext = document.getElementById('wsNext');

  if (wsViewport && wsTrack && wsSlides.length) {
    let wsIndex = 0;
    const total = wsSlides.length;

    const updateWorkspace = (idx) => {
      wsIndex = ((idx % total) + total) % total;
      wsTrack.style.transform = `translate3d(-${wsIndex * 100}%, 0, 0)`;
      if (wsIndicator) {
        wsIndicator.style.transform = `translate3d(calc(${wsIndex * 100}% + ${wsIndex * 6}px), 0, 0)`;
      }
      if (wsCounter) {
        wsCounter.textContent = `0${wsIndex + 1} / 0${total}`;
      }
      wsTabs.forEach((tab, i) => {
        const on = i === wsIndex;
        tab.classList.toggle('active', on);
        tab.setAttribute('aria-selected', String(on));
      });
      wsSlides.forEach((slide, i) => {
        slide.classList.toggle('active', i === wsIndex);
        slide.setAttribute('aria-hidden', String(i !== wsIndex));
      });
    };

    wsTabs.forEach((tab) => {
      tab.addEventListener('click', () => updateWorkspace(Number(tab.dataset.slide || 0)));
      tab.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowRight') {
          e.preventDefault();
          updateWorkspace(wsIndex + 1);
          wsTabs[wsIndex]?.focus();
        } else if (e.key === 'ArrowLeft') {
          e.preventDefault();
          updateWorkspace(wsIndex - 1);
          wsTabs[wsIndex]?.focus();
        }
      });
    });

    wsPrev?.addEventListener('click', () => updateWorkspace(wsIndex - 1));
    wsNext?.addEventListener('click', () => updateWorkspace(wsIndex + 1));

    let drag = null;
    wsViewport.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || e.target.closest('button, a, pre, code')) return;
      drag = { id: e.pointerId, x0: e.clientX, y0: e.clientY, dx: 0, locked: false };
      wsViewport.classList.add('dragging');
      try { wsViewport.setPointerCapture(e.pointerId); } catch (err) { void err; }
    });

    wsViewport.addEventListener('pointermove', (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const dx = e.clientX - drag.x0;
      const dy = e.clientY - drag.y0;
      if (!drag.locked && Math.abs(dy) > Math.abs(dx) && Math.abs(dy) > 8) {
        drag = null;
        wsViewport.classList.remove('dragging');
        return;
      }
      if (Math.abs(dx) > 6) drag.locked = true;
      drag.dx = dx;
      const width = Math.max(1, wsViewport.offsetWidth);
      const offsetPct = -wsIndex * 100 + (dx / width) * 100;
      wsTrack.style.transform = `translate3d(${offsetPct.toFixed(2)}%, 0, 0)`;
    });

    const endDrag = (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const dx = drag.dx;
      drag = null;
      wsViewport.classList.remove('dragging');
      const threshold = Math.min(90, wsViewport.offsetWidth * 0.16);
      if (dx < -threshold) updateWorkspace(wsIndex + 1);
      else if (dx > threshold) updateWorkspace(wsIndex - 1);
      else updateWorkspace(wsIndex);
    };
    wsViewport.addEventListener('pointerup', endDrag);
    wsViewport.addEventListener('pointercancel', endDrag);

    updateWorkspace(0);
  }

  /* ---------- Wayland Shortcut Code Tabs ---------- */
  const SHORTCUT_CONFIGS = {
    hypr: `# The installer adds a shortcut. To change it:\nspoke shortcut "ALT + grave"\n\n# Or use the mouse back button (click a slice to pick)\nspoke shortcut "mouse:275"`,
    lua: `-- Only if you want to write it yourself\nhl.bind("SUPER + TAB", hl.dsp.exec_cmd("spoke wheel"))\nhl.on("hyprland.start", function() hl.exec_cmd("spoke") end)`,
    sway: `exec spoke\nbindsym Mod4+Tab exec spoke wheel`
  };
  const shortcutCodeEl = document.getElementById('shortcutCode');
  const shortcutTabs = document.querySelectorAll('.code-tab[data-cfg]');
  shortcutTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      shortcutTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle('active', on);
        t.setAttribute('aria-selected', String(on));
      });
      const key = tab.dataset.cfg;
      if (shortcutCodeEl && key && SHORTCUT_CONFIGS[key]) {
        shortcutCodeEl.firstElementChild.textContent = SHORTCUT_CONFIGS[key];
      }
    });
  });

  /* ---------- Linux Distro Install Tabs ---------- */
  const LINUX_BASE_INSTALL = `curl -LO https://github.com/danny19862025/spoke/releases/latest/download/spoke-linux-x86_64.tar.gz\ntar xf spoke-linux-x86_64.tar.gz\n./spoke-linux-x86_64/install.sh`;
  const DISTRO_COMMANDS = {
    arch: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Arch / CachyOS / EndeavourOS / Manjaro)\nsudo pacman -S --needed wl-clipboard grim slurp wireplumber curl`,
    gentoo: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Gentoo)\nsudo emerge --ask --noreplace gui-apps/wl-clipboard gui-apps/grim gui-apps/slurp media-video/wireplumber net-misc/curl`,
    fedora: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Fedora / Nobara / Ultramarine)\nsudo dnf install wl-clipboard grim slurp wireplumber curl\n# Atomic Fedora / Silverblue / Sway Atomic:\n# rpm-ostree install wl-clipboard grim slurp wireplumber curl`,
    debian: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Debian / Ubuntu / Pop!_OS / Mint)\nsudo apt install wl-clipboard grim slurp wireplumber curl`,
    opensuse: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (openSUSE Tumbleweed / Slowroll / Leap)\nsudo zypper install wl-clipboard grim slurp wireplumber curl`,
    nixos: `# Try without installing\nnix run github:danny19862025/spoke\n\n# Or add to flake.nix inputs\nspoke = {\n  url = "github:danny19862025/spoke";\n  inputs.nixpkgs.follows = "nixpkgs";\n};\n# environment.systemPackages = [ spoke.packages.x86_64-linux.default ];`,
    void: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Void Linux)\nsudo xbps-install -S wl-clipboard grim slurp wireplumber curl`,
    alpine: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Alpine Linux)\nsudo apk add wl-clipboard grim slurp wireplumber curl`,
    solus: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (Solus)\nsudo eopkg install wl-clipboard grim slurp wireplumber curl`,
    other: `${LINUX_BASE_INSTALL}\n\n# Optional helper tools (any other Wayland distro)\n# Install: wl-clipboard, grim, slurp, wireplumber, curl`
  };
  const linuxInstallCodeEl = document.getElementById('linuxInstallCode');
  const linuxPaneMeta = document.getElementById('linuxPaneMeta');
  const nixPaneMeta = document.getElementById('nixPaneMeta');
  const distroTabs = document.querySelectorAll('.distro-tab[data-distro]');
  distroTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      distroTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle('active', on);
        t.setAttribute('aria-selected', String(on));
      });
      const key = tab.dataset.distro;
      if (linuxInstallCodeEl && key && DISTRO_COMMANDS[key]) {
        linuxInstallCodeEl.firstElementChild.textContent = DISTRO_COMMANDS[key];
      }
      const isNix = key === 'nixos';
      if (linuxPaneMeta) linuxPaneMeta.hidden = isNix;
      if (nixPaneMeta) nixPaneMeta.hidden = !isNix;
    });
  });

  /* ---------- Theme & Transparency Lab (exact crates/spoke-core/src/theme.rs palettes) ---------- */
  const SPOKE_THEMES = [
    { id: 'obsidian-glass', label: 'Obsidian Glass', light: false, ring: [34, 46, 66, 224], hub: [28, 36, 50, 242], hover: [112, 146, 194, 72], rim: [190, 212, 240, 74], accent: '#8AB4F8', dot: '#4ADE80', canvas: '#181A1F', card: '#262930', text: '#F4F6FA', sub: '#9AA2B0' },
    { id: 'linear-carbon', label: 'Linear Carbon', light: false, ring: [18, 19, 22, 236], hub: [12, 13, 15, 246], hover: [113, 112, 255, 64], rim: [255, 255, 255, 42], accent: '#828FFF', dot: '#4ADE80', canvas: '#0A0B0D', card: '#18191D', text: '#F7F8F8', sub: '#8E939C' },
    { id: 'raycast-ember', label: 'Raycast Ember', light: false, ring: [20, 21, 24, 236], hub: [13, 14, 16, 246], hover: [255, 99, 99, 60], rim: [255, 255, 255, 40], accent: '#FF7070', dot: '#4ADE80', canvas: '#0C0D0F', card: '#1A1B1F', text: '#FAFAFB', sub: '#9C9C9E' },
    { id: 'nordic-slate', label: 'Nordic Slate', light: false, ring: [42, 49, 64, 232], hub: [33, 39, 51, 244], hover: [136, 192, 208, 64], rim: [216, 222, 233, 54], accent: '#88C0D0', dot: '#A3BE8C', canvas: '#1E222B', card: '#2E3440', text: '#ECEFF4', sub: '#B0BACA' },
    { id: 'deep-moss', label: 'Deep Moss', light: false, ring: [24, 36, 32, 234], hub: [18, 27, 24, 245], hover: [110, 212, 162, 58], rim: [190, 224, 206, 52], accent: '#6ED4A2', dot: '#86EFAC', canvas: '#0F1613', card: '#1C2823', text: '#EEF5F1', sub: '#9AB0A6' },
    { id: 'terracotta-dusk', label: 'Terracotta Dusk', light: false, ring: [38, 30, 28, 234], hub: [28, 22, 20, 245], hover: [224, 138, 102, 62], rim: [240, 216, 204, 52], accent: '#E8926E', dot: '#86DA94', canvas: '#161211', card: '#29211E', text: '#F8F2EE', sub: '#B8A49C' },
    { id: 'warm-alabaster', label: 'Warm Alabaster', light: true, ring: [244, 242, 236, 238], hub: [232, 229, 221, 246], hover: [37, 99, 235, 42], rim: [28, 32, 40, 44], accent: '#2563EB', dot: '#16A34A', canvas: '#F5F4F0', card: '#FCFBF8', text: '#181A20', sub: '#5A606C' },
    { id: 'arctic-frost', label: 'Arctic Frost', light: true, ring: [236, 242, 249, 238], hub: [222, 231, 242, 246], hover: [14, 116, 144, 44], rim: [15, 23, 42, 42], accent: '#0E7490', dot: '#16A34A', canvas: '#EEF3F8', card: '#F9FBFE', text: '#0F172A', sub: '#475569' }
  ];

  const themeGrid = document.getElementById('themeGrid');
  const labWheelSvg = document.getElementById('labWheelSvg');
  const labHub = document.getElementById('labHub');
  const labThemeTitle = document.getElementById('labThemeTitle');
  const labProgressFill = document.getElementById('labProgressFill');
  const transparencyRange = document.getElementById('transparencyRange');
  const transparencyOut = document.getElementById('transparencyOut');
  const labAlphaSummary = document.getElementById('labAlphaSummary');
  const tokRing = document.getElementById('tokRing');
  const tokAccent = document.getElementById('tokAccent');
  const tokCanvas = document.getElementById('tokCanvas');
  const tokPolarity = document.getElementById('tokPolarity');

  let currentTheme = SPOKE_THEMES[0];
  let transparency = 0;

  const toHex = ([r, g, b]) => `#${[r, g, b].map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase()}`;
  const fadedRgba = ([r, g, b, a], pct) => {
    const kept = (100 - Math.min(100, pct)) / 100;
    return `rgba(${r}, ${g}, ${b}, ${((a / 255) * kept).toFixed(3)})`;
  };
  const solidRgba = ([r, g, b, a]) => `rgba(${r}, ${g}, ${b}, ${(a / 255).toFixed(3)})`;

  function renderThemeLab() {
    if (!labWheelSvg || !labHub) return;
    const t = currentTheme;
    const ringFill = fadedRgba(t.ring, transparency);
    const hubFill = fadedRgba(t.hub, transparency);
    const hoverFill = solidRgba(t.hover);
    const rimStroke = solidRgba(t.rim);
    const labels = ['Edge', 'Files', 'Notes', 'Term', 'Awake', 'Tools'];
    const cx = 140;
    const cy = 140;
    const rOut = 132;
    const rIn = 62;
    const step = 60;

    let markup = `<circle cx="${cx}" cy="${cy}" r="${rOut}" fill="${ringFill}" stroke="${rimStroke}" stroke-width="1.5"/>`;
    labels.forEach((lbl, i) => {
      const a0 = -120 + i * step;
      const a1 = a0 + step;
      const mid = (a0 + a1) / 2;
      const [lx, ly] = polar(cx, cy, 98, mid);
      const [dx0, dy0] = polar(cx, cy, rIn + 2, a0);
      const [dx1, dy1] = polar(cx, cy, rOut - 2, a0);
      if (i === 0) {
        markup += `<path d="${wedgePath(cx, cy, rIn, rOut, a0, a1)}" fill="${hoverFill}"/>`;
        markup += `<path d="${arcPath(cx, cy, rOut - 3, a0 + 4, a1 - 4)}" fill="none" stroke="${t.accent}" stroke-width="3" stroke-linecap="round"/>`;
      }
      markup += `<line x1="${dx0.toFixed(1)}" y1="${dy0.toFixed(1)}" x2="${dx1.toFixed(1)}" y2="${dy1.toFixed(1)}" stroke="${rimStroke}" stroke-width="1"/>`;
      markup += `<text x="${lx.toFixed(1)}" y="${(ly + 4).toFixed(1)}" fill="${t.text}" font-size="11" font-weight="500" text-anchor="middle">${lbl}</text>`;
      if (i < 4) {
        markup += `<circle cx="${lx.toFixed(1)}" cy="${(ly + 14).toFixed(1)}" r="2.4" fill="${t.dot}"/>`;
      }
    });
    markup += `<circle cx="${cx}" cy="${cy}" r="${rIn}" fill="${hubFill}" stroke="${t.accent}" stroke-width="2.5"/>`;
    labWheelSvg.innerHTML = markup;

    labHub.style.color = t.text;
    if (labThemeTitle) labThemeTitle.textContent = t.label;
    if (labProgressFill) labProgressFill.style.background = t.accent;
    if (tokRing) tokRing.textContent = toHex(t.ring);
    if (tokAccent) tokAccent.textContent = t.accent;
    if (tokCanvas) tokCanvas.textContent = t.canvas;
    if (tokPolarity) tokPolarity.textContent = t.light ? tr('Light') : tr('Dark');
    if (transparencyOut) transparencyOut.textContent = `${transparency}%`;
    if (labAlphaSummary) labAlphaSummary.textContent = tr('{n}% transparency').replace('{n}', transparency);
  }

  if (themeGrid) {
    SPOKE_THEMES.forEach((t, idx) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'theme-swatch';
      btn.setAttribute('role', 'radio');
      btn.setAttribute('aria-checked', String(idx === 0));
      btn.style.backgroundColor = t.card;
      btn.style.color = t.text;
      btn.innerHTML = `<span class="swatch-dot" style="background:${t.accent}"></span><span class="swatch-name">${t.label}</span>`;
      btn.addEventListener('click', () => {
        currentTheme = t;
        themeGrid.querySelectorAll('.theme-swatch').forEach((el) => el.setAttribute('aria-checked', String(el === btn)));
        renderThemeLab();
      });
      themeGrid.append(btn);
    });
    Array.from(themeGrid.children).forEach((child, i) => child.style.setProperty('--idx', String(i)));
    renderThemeLab();
  }

  if (transparencyRange) {
    transparencyRange.addEventListener('input', () => {
      transparency = Number(transparencyRange.value);
      renderThemeLab();
    });
  }

  /* ---------- Install Platform Tabs ---------- */
  const installTabs = document.querySelectorAll('.install-tab');
  const installPanes = document.querySelectorAll('.install-pane');
  installTabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      const os = tab.dataset.os;
      installTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle('active', on);
        t.setAttribute('aria-selected', String(on));
      });
      installPanes.forEach((pane) => {
        pane.hidden = pane.dataset.pane !== os;
      });
    });
  });

  /* ---------- Copy Code Buttons ---------- */
  document.querySelectorAll('.copy-btn').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const target = document.getElementById(btn.dataset.copyTarget || '');
      if (!target) return;
      try {
        await navigator.clipboard.writeText(target.textContent || '');
        const prev = btn.textContent;
        btn.textContent = tr('Copied');
        setTimeout(() => { btn.textContent = prev; }, 1600);
      } catch (err) {
        void err;
      }
    });
  });

  /* ---------- FAQ Accordion ---------- */
  document.querySelectorAll('.q button').forEach((btn) => {
    btn.addEventListener('click', () => {
      const row = btn.closest('.q');
      if (!row) return;
      const open = row.classList.toggle('open');
      btn.setAttribute('aria-expanded', String(open));
    });
  });

  /* ---------- Terminus Spotlight ---------- */
  const term = document.getElementById('terminusCard');
  if (term && !reducedMotion) {
    term.addEventListener('pointermove', (e) => {
      const r = term.getBoundingClientRect();
      term.style.setProperty('--mx', `${e.clientX - r.left}px`);
      term.style.setProperty('--my', `${e.clientY - r.top}px`);
    });
  }
})();
