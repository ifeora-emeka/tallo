// Bundles the POC app into self-contained scripts (no module loader) for each engine.
import { build } from "esbuild";

for (const mode of ["development", "production"]) {
  await build({
    entryPoints: ["js/index.jsx"],
    outfile: `dist/app.${mode === "production" ? "prod" : "dev"}.js`,
    bundle: true,
    format: "iife",
    platform: "neutral",
    mainFields: ["main", "module"],
    target: "es2020",
    jsx: "automatic",
    minify: mode === "production",
    define: { "process.env.NODE_ENV": JSON.stringify(mode) },
    logLevel: "info",
  });
}
