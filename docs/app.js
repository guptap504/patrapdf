/* ==========================================================================
   PatraPDF Landing Page: Progressive Enhancement & Interactive Controls
   ========================================================================== */

(() => {
  "use strict";

  const REPO = "guptap504/patrapdf";
  const FALLBACK_VERSION = "0.8.1";
  const RELEASES_LATEST_URL = `https://github.com/${REPO}/releases/latest`;
  const API_LATEST_URL = `https://api.github.com/repos/${REPO}/releases/latest`;
  const CACHE_KEY = "patrapdf_latest_release_v1";
  const CACHE_TTL_MS = 15 * 60 * 1000;

  /* ------------------------------------------------------------------------
     1. Theme Switcher (Archival Paper <-> Carbon Desk)
     ------------------------------------------------------------------------ */
  const themeBtn = document.getElementById("theme-toggle");
  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const current = document.documentElement.getAttribute("data-theme");
      const next = current === "dark" ? "light" : "dark";
      document.documentElement.setAttribute("data-theme", next);
      try {
        localStorage.setItem("patrapdf-theme", next);
      } catch (_) {}
    });
  }

  /* ------------------------------------------------------------------------
     2. Visitor OS & Architecture Detection
     ------------------------------------------------------------------------ */
  function detectPlatform() {
    const ua = navigator.userAgent || "";
    const platform = (
      (navigator.userAgentData && navigator.userAgentData.platform) ||
      navigator.platform ||
      ""
    ).toLowerCase();

    if (platform.includes("win") || /Windows/i.test(ua)) {
      return { os: "windows", primaryAsset: "windows-setup", kbd: "pc" };
    }
    if (
      platform.includes("linux") ||
      (/Linux/i.test(ua) && !/Android/i.test(ua))
    ) {
      return { os: "linux", primaryAsset: "linux-appimage", kbd: "pc" };
    }
    if (platform.includes("mac") || /Macintosh|Mac OS X/i.test(ua)) {
      return { os: "macos", primaryAsset: "macos-arm64", kbd: "mac" };
    }
    return { os: "macos", primaryAsset: "macos-arm64", kbd: "mac" };
  }

  const detected = detectPlatform();

  // Refine Intel vs Apple Silicon on macOS where High-Entropy UA Client Hints exist
  if (
    detected.os === "macos" &&
    navigator.userAgentData &&
    typeof navigator.userAgentData.getHighEntropyValues === "function"
  ) {
    navigator.userAgentData
      .getHighEntropyValues(["architecture"])
      .then((hints) => {
        if (hints && hints.architecture === "x86") {
          detected.primaryAsset = "macos-x86_64";
          applyHeroDownload();
        }
      })
      .catch(() => {});
  }

  /* ------------------------------------------------------------------------
     3. Release Asset Catalog & Live GitHub Releases Hydration
     ------------------------------------------------------------------------ */
  function buildFallbackUrls(version) {
    const base = `https://github.com/${REPO}/releases/download/v${version}`;
    return {
      "macos-arm64": `${base}/PatraPDF-${version}-macos-arm64.dmg`,
      "macos-x86_64": `${base}/PatraPDF-${version}-macos-x86_64.dmg`,
      "windows-setup": `${base}/PatraPDF-${version}-windows-x64-setup.exe`,
      "windows-portable": `${base}/PatraPDF-${version}-windows-x64-portable.zip`,
      "linux-appimage": `${base}/PatraPDF-${version}-linux-x86_64.AppImage`,
      "linux-deb": RELEASES_LATEST_URL,
      "linux-rpm": RELEASES_LATEST_URL,
      sha256sums: `${base}/SHA256SUMS.txt`,
      minisig: `${base}/SHA256SUMS.txt.minisig`,
    };
  }

  let currentVersion = FALLBACK_VERSION;
  const assetUrls = buildFallbackUrls(FALLBACK_VERSION);
  const assetSizes = {};

  const HERO_BUTTON_CONFIG = {
    "macos-arm64": {
      label: "Download for macOS",
      meta: "Apple Silicon · .dmg",
      altHtml:
        'Using an Intel Mac? <a href="#" data-asset="macos-x86_64">Download macOS x86_64 (.dmg)</a> · <a href="#download">Windows &amp; Linux packages ↓</a>',
    },
    "macos-x86_64": {
      label: "Download for macOS",
      meta: "Intel · .dmg",
      altHtml:
        'On Apple Silicon? <a href="#" data-asset="macos-arm64">Download macOS arm64 (.dmg)</a> · <a href="#download">Windows &amp; Linux packages ↓</a>',
    },
    "windows-setup": {
      label: "Download for Windows",
      meta: "x64 Installer · .exe",
      altHtml:
        'Prefer no installer? <a href="#" data-asset="windows-portable">Portable .zip</a> · <a href="#download">macOS &amp; Linux packages ↓</a>',
    },
    "linux-appimage": {
      label: "Download for Linux",
      meta: "x86_64 · AppImage",
      altHtml:
        'Also packaged as <a href="#" data-asset="linux-deb">.deb</a> &amp; <a href="#" data-asset="linux-rpm">.rpm</a> · <a href="#download">macOS &amp; Windows ↓</a>',
    },
  };

  function formatBytes(bytes) {
    if (!bytes || typeof bytes !== "number") return "";
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
  }

  function syncAssetLinks() {
    document.querySelectorAll("[data-asset]").forEach((el) => {
      const key = el.getAttribute("data-asset");
      if (key && assetUrls[key]) {
        el.setAttribute("href", assetUrls[key]);
      }
    });

    document.querySelectorAll("[data-asset-size]").forEach((el) => {
      const key = el.getAttribute("data-asset-size");
      if (key && assetSizes[key]) {
        const base = el.getAttribute("data-label") || "";
        el.textContent = base ? `${base} · ${assetSizes[key]}` : assetSizes[key];
      }
    });

    document.querySelectorAll("[data-version]").forEach((el) => {
      el.textContent = `v${currentVersion}`;
    });
  }

  function applyHeroDownload() {
    const primaryBtn = document.getElementById("hero-download-btn");
    const primaryLabel = document.getElementById("hero-download-label");
    const primaryMeta = document.getElementById("hero-download-meta");
    const subline = document.getElementById("hero-download-subline");

    const cfg =
      HERO_BUTTON_CONFIG[detected.primaryAsset] ||
      HERO_BUTTON_CONFIG["macos-arm64"];

    if (primaryBtn && primaryLabel && primaryMeta) {
      primaryBtn.setAttribute("data-asset", detected.primaryAsset);
      primaryBtn.setAttribute("href", assetUrls[detected.primaryAsset]);
      primaryLabel.textContent = cfg.label;
      const sizeSuffix = assetSizes[detected.primaryAsset]
        ? ` · ${assetSizes[detected.primaryAsset]}`
        : "";
      primaryMeta.textContent = `${cfg.meta}${sizeSuffix}`;
    }

    if (subline) {
      subline.innerHTML = cfg.altHtml;
    }

    // Highlight matching platform card in § 05
    document.querySelectorAll(".platform-card[data-os]").forEach((card) => {
      card.classList.toggle(
        "is-detected",
        card.getAttribute("data-os") === detected.os
      );
    });

    syncAssetLinks();
  }

  function classifyAsset(name) {
    if (name === "SHA256SUMS.txt") return "sha256sums";
    if (name === "SHA256SUMS.txt.minisig") return "minisig";
    if (name.endsWith("-macos-arm64.dmg")) return "macos-arm64";
    if (name.endsWith("-macos-x86_64.dmg")) return "macos-x86_64";
    if (name.endsWith("-windows-x64-setup.exe")) return "windows-setup";
    if (name.endsWith("-windows-x64-portable.zip")) return "windows-portable";
    if (name.endsWith(".AppImage")) return "linux-appimage";
    if (name.endsWith(".deb")) return "linux-deb";
    if (name.endsWith(".rpm")) return "linux-rpm";
    return null;
  }

  function applyReleasePayload(release) {
    if (!release || release.draft || release.prerelease || !release.tag_name) {
      return;
    }
    const cleanVer = String(release.tag_name).replace(/^v/, "");
    if (cleanVer) {
      currentVersion = cleanVer;
      Object.assign(assetUrls, buildFallbackUrls(cleanVer));
    }
    if (Array.isArray(release.assets)) {
      release.assets.forEach((asset) => {
        if (!asset || !asset.name || !asset.browser_download_url) return;
        const key = classifyAsset(asset.name);
        if (key) {
          assetUrls[key] = asset.browser_download_url;
          if (asset.size) {
            assetSizes[key] = formatBytes(asset.size);
          }
        }
      });
    }
    applyHeroDownload();
  }

  async function hydrateLatestRelease() {
    try {
      const cachedRaw = sessionStorage.getItem(CACHE_KEY);
      if (cachedRaw) {
        const cached = JSON.parse(cachedRaw);
        if (cached && Date.now() - cached.ts < CACHE_TTL_MS && cached.data) {
          applyReleasePayload(cached.data);
          return;
        }
      }
    } catch (_) {}

    try {
      const res = await fetch(API_LATEST_URL, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) return;
      const data = await res.json();
      applyReleasePayload(data);
      try {
        sessionStorage.setItem(
          CACHE_KEY,
          JSON.stringify({ ts: Date.now(), data })
        );
      } catch (_) {}
    } catch (_) {
      // Offline or blocked: static fallback URLs remain active.
    }
  }

  /* ------------------------------------------------------------------------
     4. Keyboard Shortcut OS Switcher (macOS ⌘ <-> Windows & Linux Ctrl)
     ------------------------------------------------------------------------ */
  let activeKbdMode = detected.kbd;

  const CALLOUTS = {
    "1": {
      title: "Fillable AcroForm fields.",
      body: "Type directly into a PDF's own text boxes, tick checkboxes, and choose from lists; the saved copy remains a live fillable form.",
      mac: "Tab / ⇧Tab",
      pc: "Tab / Shift+Tab",
    },
    "2": {
      title: "Highlights, ink & geometric shapes.",
      body: "Drag over sentences to highlight, sketch freehand notes, or place rectangles, ovals, lines, and arrows in custom colours and line widths.",
      mac: "⌘Z to undo",
      pc: "Ctrl+Z to undo",
    },
    "3": {
      title: "True content-stream redaction.",
      body: "Cover sensitive text or IDs in black or white; everything underneath, along with every copy of redacted form values, is stripped from the saved file.",
      mac: "⌘S saves clean copy",
      pc: "Ctrl+S saves clean copy",
    },
    "4": {
      title: "Signatures with paper removed.",
      body: "Add a PNG or JPG photo of your signature once; PatraPDF removes the paper background automatically and keeps your library ready to drag onto any line.",
      mac: "⇧⌘S add signature",
      pc: "Ctrl+Shift+S add signature",
    },
    "5": {
      title: "Reorder, rotate, watermark & merge.",
      body: "Drag thumbnails to rearrange pages, rotate left or right, stamp watermarks, or pull selected pages (e.g. 1-3, 5) in from another PDF.",
      mac: "⌘L / ⌘R rotate",
      pc: "Ctrl+L / Ctrl+R rotate",
    },
  };

  let activeCalloutId = "1";

  function renderCallout(id) {
    activeCalloutId = id;
    const item = CALLOUTS[id];
    if (!item) return;

    document.querySelectorAll(".hotspot-pin[data-callout]").forEach((pin) => {
      pin.setAttribute(
        "aria-pressed",
        pin.getAttribute("data-callout") === id ? "true" : "false"
      );
    });

    document.querySelectorAll(".callout-pill[data-callout]").forEach((pill) => {
      pill.setAttribute(
        "aria-selected",
        pill.getAttribute("data-callout") === id ? "true" : "false"
      );
    });

    const textEl = document.getElementById("callout-detail-text");
    const kbdEl = document.getElementById("callout-detail-kbd");
    if (textEl) {
      textEl.innerHTML = "";
      const strong = document.createElement("strong");
      strong.textContent = item.title + " ";
      textEl.appendChild(strong);
      textEl.appendChild(document.createTextNode(item.body));
    }
    if (kbdEl) {
      kbdEl.textContent = activeKbdMode === "mac" ? item.mac : item.pc;
    }
  }

  function applyKeyboardPlatform(mode) {
    activeKbdMode = mode === "pc" ? "pc" : "mac";

    document.querySelectorAll(".os-kbd-btn[data-kbd-mode]").forEach((btn) => {
      btn.setAttribute(
        "aria-selected",
        btn.getAttribute("data-kbd-mode") === activeKbdMode ? "true" : "false"
      );
    });

    document.querySelectorAll("kbd[data-mac][data-pc]").forEach((kbd) => {
      kbd.textContent =
        activeKbdMode === "mac"
          ? kbd.getAttribute("data-mac")
          : kbd.getAttribute("data-pc");
    });

    renderCallout(activeCalloutId);
  }

  document.querySelectorAll("[data-callout]").forEach((el) => {
    const id = el.getAttribute("data-callout");
    el.addEventListener("click", () => renderCallout(id));
    el.addEventListener("mouseenter", () => renderCallout(id));
  });

  document.querySelectorAll(".os-kbd-btn[data-kbd-mode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      applyKeyboardPlatform(btn.getAttribute("data-kbd-mode"));
    });
  });

  /* ------------------------------------------------------------------------
     5. Before / After Scan Clean-Up Split Curtain
     ------------------------------------------------------------------------ */
  const compareStage = document.getElementById("compare-stage");
  const compareRange = document.getElementById("compare-range");
  const presetBtns = document.querySelectorAll(".scanner-preset-btn[data-split]");

  function setSplit(percent, activePreset) {
    const clamped = Math.max(0, Math.min(100, Number(percent)));
    if (compareStage) {
      compareStage.style.setProperty("--split", `${clamped}%`);
    }
    if (compareRange) {
      compareRange.value = String(clamped);
    }
    presetBtns.forEach((btn) => {
      const target = Number(btn.getAttribute("data-split"));
      const match =
        activePreset !== undefined
          ? btn === activePreset
          : Math.abs(target - clamped) <= 3;
      btn.classList.toggle("is-active", match);
    });
  }

  if (compareRange) {
    compareRange.addEventListener("input", (e) => {
      setSplit(e.target.value);
    });
  }

  presetBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      setSplit(btn.getAttribute("data-split"), btn);
    });
  });

  /* ------------------------------------------------------------------------
     6. True Redaction X-Ray Inspector
     ------------------------------------------------------------------------ */
  const xrayPanel = document.getElementById("xray-panel");
  const xrayStream = document.getElementById("xray-stream");
  const xrayStatus = document.getElementById("xray-status");
  const redactionBar = document.getElementById("xray-redaction-bar");

  function setXrayMode(mode) {
    const isNaive = mode === "naive";
    if (!xrayPanel) return;

    xrayPanel.setAttribute("data-mode", isNaive ? "naive" : "patrapdf");

    document.querySelectorAll(".xray-btn[data-xray]").forEach((btn) => {
      btn.setAttribute(
        "aria-selected",
        btn.getAttribute("data-xray") === mode ? "true" : "false"
      );
    });

    if (redactionBar) {
      redactionBar.textContent = isNaive ? "EMP-8841-902" : "REDACTED";
    }

    if (xrayStream) {
      if (isNaive) {
        xrayStream.innerHTML =
          '<span class="stream-comment">% Naive overlay: draws a black box on top, leaves text underneath!</span>\n' +
          'BT /F1 10 Tf 412 518 Td <span class="stream-leak">(EMP-8841-902) Tj</span> ET\n' +
          "0 0 0 rg 408 514 96 16 re f\n" +
          '<span class="stream-leak">/V (EMP-8841-902)</span> <span class="stream-comment">% Still selectable &amp; searchable in file bytes</span>';
      } else {
        xrayStream.innerHTML =
          '<span class="stream-comment">% PatraPDF saved object tree: underlying content &amp; form values purged</span>\n' +
          '<span class="stream-safe">% Glyphs &amp; vector paths under box: REMOVED</span>\n' +
          "0 0 0 rg 408 514 96 16 re f\n" +
          '<span class="stream-safe">% /AcroForm field value copies: REMOVED</span>';
      }
    }

    if (xrayStatus) {
      xrayStatus.className = isNaive
        ? "status-banner is-danger"
        : "status-banner is-safe";
      xrayStatus.textContent = isNaive
        ? "Warning: Copy-paste or a hex viewer still extracts EMP-8841-902."
        : "Verified: Underlying text, paths, and form values no longer exist in the saved PDF.";
    }
  }

  document.querySelectorAll(".xray-btn[data-xray]").forEach((btn) => {
    btn.addEventListener("click", () => {
      setXrayMode(btn.getAttribute("data-xray"));
    });
  });

  /* ------------------------------------------------------------------------
     7. Copy-to-Clipboard Helpers (Minisign Public Key & Cargo Command)
     ------------------------------------------------------------------------ */
  document.querySelectorAll("[data-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const text = btn.getAttribute("data-copy");
      if (!text) return;
      const original = btn.textContent;
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = "Copied";
      } catch (_) {
        btn.textContent = "Select & copy";
      }
      setTimeout(() => {
        btn.textContent = original;
      }, 1800);
    });
  });

  /* ------------------------------------------------------------------------
     Initialize
     ------------------------------------------------------------------------ */
  applyHeroDownload();
  applyKeyboardPlatform(detected.kbd);
  hydrateLatestRelease();
})();
