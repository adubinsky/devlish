# Build the Devlish course

From the repository root, build the browser compiler and VM from the same checkout. The course build includes both modules and the compiler adapter under dist/wasm.

```bash
bash scripts/build_wasm_runner.sh
bash crates/devlish_wasm_compiler/build.sh
cd apps/course
npm ci
npm run build-manifest
npm run build
npm run preview
```

The lessons and fixture list come from docs/course. After an edit, regenerate the manifest before building. Use the browser for calculations on sample values. File reads, service calls and policy decisions require a host that supports the requested effects. A fixture displayed in a lesson does not grant file access.
