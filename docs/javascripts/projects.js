(() => {
  const DIMS = ["platform", "category", "license"];

  const mountPlatformSprite = (platBtns) => {
    for (const btn of platBtns) {
      const pid = btn.dataset.filterPlatform;
      const svg = pid && pid !== "all" ? btn.querySelector("svg") : null;
      const sym = svg ? document.getElementById(`aw-i-${pid}`) : null;
      if (!sym) continue;
      sym.setAttribute("viewBox", svg.getAttribute("viewBox") || "0 0 24 24");
      sym.innerHTML = svg.innerHTML;
    }
  };

  const init = () => {
    const root = document.getElementById("aw-projects-app");
    if (!root || root.dataset.init) return;
    root.dataset.init = "1";

    const btns = Object.fromEntries(
      DIMS.map((d) => [d, [...root.querySelectorAll(`[data-filter-${d}]`)]])
    );
    mountPlatformSprite(btns.platform);

    const rows = [...root.querySelectorAll("tbody tr.aw-row")].map((el) => ({
      el,
      plats: new Set((el.dataset.platforms || "").split(",").filter(Boolean)),
      category: el.dataset.category || "",
      license: el.dataset.license || "",
      search: `${el.textContent || ""} ${el.dataset.search || ""}`.toLowerCase(),
      platBadges: [...el.querySelectorAll("[data-row-platform]")],
      catBadges: [...el.querySelectorAll("[data-row-category]")],
    }));

    const searchInput = root.querySelector("[data-filter-search]");
    const countEl = root.querySelector("[data-filter-count]");
    const emptyRow = root.querySelector("tbody tr.aw-empty-row");
    const countTpl = root.dataset.countTemplate || "{shown} / {total}";

    const params = new URLSearchParams(location.search);
    const valid = Object.fromEntries(
      DIMS.map((d) => {
        const key = `filter${d[0].toUpperCase()}${d.slice(1)}`;
        return [d, new Set(btns[d].map((b) => b.dataset[key]))];
      })
    );
    const state = Object.fromEntries(
      DIMS.map((d) => {
        const v = params.get(d);
        return [d, v && valid[d].has(v) ? v : "all"];
      })
    );
    const prev = { platform: null, category: null };
    let query = (params.get("q") || "").trim();
    let syncTimer = 0;
    if (searchInput && query) searchInput.value = query;

    const syncUrl = () => {
      const next = new URLSearchParams();
      for (const d of DIMS) if (state[d] !== "all") next.set(d, state[d]);
      if (query) next.set("q", query);
      const qs = next.toString();
      try {
        history.replaceState(null, "", location.pathname + (qs ? "?" + qs : "") + location.hash);
      } catch {}
    };

    const update = (sync = true, debounce = false) => {
      let shown = 0;
      const q = query.toLowerCase();
      const platChanged = state.platform !== prev.platform;
      const catChanged = state.category !== prev.category;
      prev.platform = state.platform;
      prev.category = state.category;

      for (const d of DIMS) {
        const key = `filter${d[0].toUpperCase()}${d.slice(1)}`;
        for (const b of btns[d]) b.classList.toggle("is-active", b.dataset[key] === state[d]);
      }

      for (const r of rows) {
        const ok =
          (state.platform === "all" || r.plats.has(state.platform)) &&
          (state.category === "all" || r.category === state.category) &&
          (state.license === "all" || r.license === state.license) &&
          (!q || r.search.includes(q));
        r.el.classList.toggle("aw-hidden", !ok);
        if (ok) shown += 1;
        if (platChanged) {
          for (const b of r.platBadges) {
            b.classList.toggle("is-highlighted", state.platform !== "all" && b.dataset.rowPlatform === state.platform);
          }
        }
        if (catChanged) {
          for (const b of r.catBadges) {
            b.classList.toggle("is-highlighted", state.category !== "all" && b.dataset.rowCategory === state.category);
          }
        }
      }

      if (emptyRow) emptyRow.classList.toggle("aw-hidden", shown > 0);
      if (countEl) countEl.textContent = countTpl.replace("{shown}", shown).replace("{total}", rows.length);
      if (!sync) return;
      clearTimeout(syncTimer);
      if (debounce) syncTimer = setTimeout(syncUrl, 150);
      else syncUrl();
    };

    root.addEventListener("click", (ev) => {
      const btn = ev.target.closest(
        "[data-filter-platform],[data-filter-category],[data-filter-license],[data-row-platform],[data-row-category]"
      );
      if (!btn) return;
      for (const d of DIMS) {
        const cap = `${d[0].toUpperCase()}${d.slice(1)}`;
        const v = btn.dataset[`filter${cap}`] || btn.dataset[`row${cap}`];
        if (v) {
          state[d] = state[d] === v && v !== "all" ? "all" : v;
          break;
        }
      }
      update();
    });

    searchInput?.addEventListener("input", () => {
      query = searchInput.value.trim();
      update(true, true);
    });

    update(false);
  };

  if (typeof document$ !== "undefined" && document$.subscribe) document$.subscribe(init);
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
