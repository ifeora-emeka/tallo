import { App } from "./app.jsx";
import { createRoot, dispatch, stats } from "./host.js";

let root = null;

// Entry points called by the Rust harness.
globalThis.__tallo_mount = (rows) => {
  root = createRoot();
  root.render(<App rows={rows} />);
  return root.container.id;
};
globalThis.__tallo_unmount = () => {
  root.unmount();
  return 0;
};
globalThis.__tallo_dispatch = dispatch;
globalThis.__tallo_stat = (which) => [stats.commits, stats.bytes, stats.created, stats.disposed][which] ?? 0;
