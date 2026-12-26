import { readFileSync } from "node:fs";
import { defineConfig } from "vite";

export default defineConfig({
  base: "./",
  plugins: [{
    name: "course-wasm-assets",
    apply: "build",
    buildStart() {
      // Ship the same compiler and VM as the browser SDK.
      for (const relativePath of [
        "devlish_wasm_compiler/js/compiler.mjs",
        "devlish_wasm_compiler/pkg/devlish_compiler.wasm",
        "devlish_wasm_runner/devlish_runner.wasm",
      ]) {
        const fileName = "wasm/" + relativePath.split("/").pop();
        const path = new URL("../../crates/" + relativePath, import.meta.url);
        this.emitFile({ type: "asset", fileName, source: readFileSync(path) });
      }
    },
  }],
  resolve: {
    extensions: [".ts", ".js", ".json"],
  },
  json: {
    stringify: false,
  },
  build: {
    rollupOptions: {
      external: ["/wasm/compiler.mjs"],
    },
  },
});
