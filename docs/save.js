// Keeps the tank in this browser's local storage. Used by src/save.rs.
"use strict";
(function () {
  const KEY = "krillarium.tank";
  let held = new Uint8Array(0);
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
      imports.env.krill_load = (ptr, len) => {
        new Uint8Array(wasm_memory.buffer, ptr, len).set(held.subarray(0, len));
      };
    },
  });
})();
