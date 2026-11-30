/** Layering rules for the JS workspace (ARCHITECTURE §6.3, §17 P2). */
module.exports = {
  forbidden: [
    {
      name: "ui-no-node-dom-os",
      comment: "@tallo/ui must not import Node built-ins, DOM libraries or OS modules (P2).",
      severity: "error",
      from: { path: "^packages/ui/" },
      to: { dependencyTypes: ["core"] },
    },
    {
      name: "no-react-dom",
      comment: "Framework code never depends on react-dom (CLAUDE.md rule 2).",
      severity: "error",
      from: { path: "^(packages|apps)/" },
      to: { path: "node_modules/react-dom" },
    },
    {
      name: "ui-no-react-internals",
      comment: "@tallo/ui imports @tallo/react only through its public entry.",
      severity: "error",
      from: { path: "^packages/ui/" },
      to: { path: "^packages/react/src/(?!index\\.ts$)" },
    },
    {
      name: "core-packages-no-apps",
      comment: "Dependencies point inward: packages never import apps.",
      severity: "error",
      from: { path: "^packages/" },
      to: { path: "^apps/" },
    },
    {
      name: "no-circular",
      severity: "error",
      from: {},
      to: { circular: true },
    },
  ],
  options: {
    doNotFollow: { path: "node_modules" },
    exclude: { path: "(node_modules|dist|coverage|\\.turbo)/" },
    tsPreCompilationDeps: true,
  },
};
