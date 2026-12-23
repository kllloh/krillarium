// Keeps the tank in this browser's local storage. Used by src/save.rs.
"use strict";
(function () {
  const KEY = "krillarium.tank";
  let held = new Uint8Array(0);

  // Full screen. Browsers only allow it as part of a tap, and may not count
  // one until the finger lifts.
  const page = document.documentElement;
  const filled = () => document.fullscreenElement || document.webkitFullscreenElement;
  const ask = page.requestFullscreen || page.webkitRequestFullscreen;
  const app = () => navigator.standalone || ["fullscreen", "standalone"].some((m) => window.matchMedia && matchMedia("(display-mode: " + m + ")").matches && !filled());
  const flip = () => {
    if (filled()) return Promise.resolve((document.exitFullscreen || document.webkitExitFullscreen).call(document));
    return Promise.resolve(ask.call(page, { navigationUI: "hide" }));
  };
  miniquad_add_plugin({
    name: "krillarium_save",
    version: 1,
    register_plugin(imports) {
      imports.env.krill_store = (ptr, len) => {
        try {
          const bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
          localStorage.setItem(KEY, new TextDecoder().decode(bytes));
          return 1;
        } catch (e) {
          return 0; // storage is full, or blocked by the browser
        }
      };
      imports.env.krill_load_size = () => {
        try {
          held = new TextEncoder().encode(localStorage.getItem(KEY) || "");
        } catch (e) {
          held = new Uint8Array(0);
        }
        return held.length;
      };
      // Is the main way of pointing here a finger?
      imports.env.krill_touch = () => (window.matchMedia && matchMedia("(pointer: coarse)").matches ? 1 : 0);
      // Real pixels per page pixel, which changes with the browser's own zoom.
      imports.env.krill_density = () => window.devicePixelRatio || 1;
      // 0: could be full screen, 1: is, 2: this browser cannot, 3: no browser
      // around it, so there is nothing to ask for.
      imports.env.krill_full = () => (filled() ? 1 : app() ? 3 : ask ? 0 : 2);
      imports.env.krill_flip = () => {
        flip().catch(() => {
          const again = () => flip().catch(() => {});
          window.addEventListener("pointerup", again, { once: true });
          setTimeout(() => window.removeEventListener("pointerup", again), 1500);
        });
      };
      imports.env.krill_load = (ptr, len) => {
        new Uint8Array(wasm_memory.buffer, ptr, len).set(held.subarray(0, len));
      };
    },
  });
})();
