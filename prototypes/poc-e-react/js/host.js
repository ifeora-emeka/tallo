// POC E: a react-reconciler host config (mutation mode) that turns React commits into
// one binary mutation batch per commit (docs/ARCHITECTURE.md §7.3, §11). Wire format
// matches prototypes/poc-d-js-engine/src/protocol.rs.
import Reconciler from "react-reconciler";
import {
  DefaultEventPriority,
  DiscreteEventPriority,
  NoEventPriority,
  ConcurrentRoot,
} from "react-reconciler/constants";
import { createContext } from "react";

const OP = { CREATE: 1, CREATE_TEXT: 2, APPEND: 3, INSERT: 4, REMOVE: 5, SET_TEXT: 6, SET_PROPS: 7, SET_MASK: 8, DISPOSE: 9, COMMIT: 255 };
const HOST = { root: 0, box: 1, text: 2, button: 3 };
const EVENT_PRESS = 1;

// ---- Encoder (the optimised one from POC D, plus props) ----
let buf = new Uint8Array(1 << 16);
let pos = 0;
const f64 = new Float64Array(1);
const f64b = new Uint8Array(f64.buffer);

function grow(n) {
  if (pos + n <= buf.length) return;
  let cap = buf.length * 2;
  while (cap < pos + n) cap *= 2;
  const next = new Uint8Array(cap);
  next.set(buf.subarray(0, pos));
  buf = next;
}
function u8(v) { grow(1); buf[pos++] = v; }
function u16(v) { grow(2); buf[pos++] = v & 255; buf[pos++] = (v >>> 8) & 255; }
function u32(v) {
  grow(4);
  buf[pos] = v & 255; buf[pos + 1] = (v >>> 8) & 255; buf[pos + 2] = (v >>> 16) & 255; buf[pos + 3] = v >>> 24;
  pos += 4;
}
function str(s) {
  const n = s.length;
  grow(4 + n * 3);
  const lenAt = pos;
  pos += 4;
  let p = pos;
  for (let i = 0; i < n; i++) {
    let c = s.charCodeAt(i);
    if (c < 0x80) { buf[p++] = c; continue; }
    if (c >= 0xd800 && c < 0xdc00 && i + 1 < n) {
      const d = s.charCodeAt(i + 1);
      if (d >= 0xdc00 && d < 0xe000) {
        c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00); i++;
        buf[p++] = 0xf0 | (c >> 18); buf[p++] = 0x80 | ((c >> 12) & 63);
        buf[p++] = 0x80 | ((c >> 6) & 63); buf[p++] = 0x80 | (c & 63);
        continue;
      }
    }
    if (c < 0x800) { buf[p++] = 0xc0 | (c >> 6); buf[p++] = 0x80 | (c & 63); }
    else { buf[p++] = 0xe0 | (c >> 12); buf[p++] = 0x80 | ((c >> 6) & 63); buf[p++] = 0x80 | (c & 63); }
  }
  const len = p - pos;
  pos = lenAt; u32(len); pos = p;
}
function value(v) {
  if (v === undefined || v === null) u8(0);
  else if (v === false) u8(1);
  else if (v === true) u8(2);
  else if (typeof v === "number") { u8(3); f64[0] = v; grow(8); buf.set(f64b, pos); pos += 8; }
  else { u8(4); str(String(v)); }
}

// ---- Instances, events ----
let nextId = 1;
let commitSeq = 0;
// Latest props per node id; event handlers stay in JS, only the mask crosses (§7.3).
const propsById = new Map();
export const stats = { commits: 0, bytes: 0, created: 0, disposed: 0 };

function isBridged(key, v) {
  return key !== "children" && typeof v !== "function" && typeof v !== "object";
}
function maskOf(props) {
  return typeof props.onPress === "function" ? EVENT_PRESS : 0;
}
function writeProps(id, props, prev) {
  const keys = [];
  for (const k in props) if (isBridged(k, props[k]) && (!prev || prev[k] !== props[k])) keys.push(k);
  if (prev) for (const k in prev) if (isBridged(k, prev[k]) && !(k in props)) keys.push(k);
  if (keys.length === 0) return;
  u8(OP.SET_PROPS); u32(id); u16(keys.length);
  for (const k of keys) { str(k); value(props[k]); }
}

function flush() {
  if (pos === 0) return;
  u8(OP.COMMIT); u32(++commitSeq);
  stats.commits++;
  stats.bytes += pos;
  __tallo_commit(buf.buffer.slice(0, pos));
  pos = 0;
}

const TEXT_CONTEXT = { inText: true };
const BOX_CONTEXT = { inText: false };

let currentUpdatePriority = NoEventPriority;

const config = {
  rendererPackageName: "@tallo/poc-e",
  rendererVersion: "0.0.0",
  supportsMutation: true,
  supportsPersistence: false,
  supportsHydration: false,
  // Optional feature groups React probes for; none apply to a non-DOM host.
  supportsResources: false,
  supportsSingletons: false,
  supportsTestSelectors: false,
  isPrimaryRenderer: true,
  supportsMicrotasks: true,
  scheduleMicrotask: (fn) => queueMicrotask(fn),
  scheduleTimeout: (fn, ms) => setTimeout(fn, ms),
  cancelTimeout: (id) => clearTimeout(id),
  noTimeout: -1,

  getRootHostContext: () => BOX_CONTEXT,
  getChildHostContext: (_parent, type) => (type === "text" ? TEXT_CONTEXT : BOX_CONTEXT),
  shouldSetTextContent: () => false,

  createInstance(type, props) {
    const host = HOST[type];
    if (host === undefined || host === HOST.root) throw new Error(`Unknown host component "${type}"`);
    const id = nextId++;
    u8(OP.CREATE); u32(id); u8(host);
    writeProps(id, props, null);
    const mask = maskOf(props);
    if (mask) { u8(OP.SET_MASK); u32(id); u32(mask); }
    propsById.set(id, props);
    stats.created++;
    return { id, type };
  },
  createTextInstance(text, _root, hostContext) {
    // FRAMEWORK-SPEC §3: raw strings must be inside <Text>.
    if (!hostContext.inText) throw new Error(`Text "${text}" must be rendered inside <Text>`);
    const id = nextId++;
    u8(OP.CREATE_TEXT); u32(id); str(text);
    stats.created++;
    return { id, type: "#text" };
  },
  appendInitialChild: (parent, child) => { u8(OP.APPEND); u32(parent.id); u32(child.id); },
  finalizeInitialChildren: () => false,
  appendChild: (parent, child) => { u8(OP.APPEND); u32(parent.id); u32(child.id); },
  appendChildToContainer: (c, child) => { u8(OP.APPEND); u32(c.id); u32(child.id); },
  insertBefore: (parent, child, before) => { u8(OP.INSERT); u32(parent.id); u32(child.id); u32(before.id); },
  insertInContainerBefore: (c, child, before) => { u8(OP.INSERT); u32(c.id); u32(child.id); u32(before.id); },
  // Mutation-mode React only calls removeChild for deletions (moves use insertBefore /
  // appendChild), so the subtree is released in the same commit: Dispose is recursive
  // in the runtime (ARCHITECTURE §7.3).
  removeChild: (parent, child) => { u8(OP.REMOVE); u32(parent.id); u32(child.id); u8(OP.DISPOSE); u32(child.id); },
  removeChildFromContainer: (c, child) => { u8(OP.REMOVE); u32(c.id); u32(child.id); u8(OP.DISPOSE); u32(child.id); },
  commitTextUpdate: (inst, _old, text) => { u8(OP.SET_TEXT); u32(inst.id); str(text); },
  commitUpdate(inst, _type, oldProps, newProps) {
    writeProps(inst.id, newProps, oldProps);
    const mask = maskOf(newProps);
    if (mask !== maskOf(oldProps)) { u8(OP.SET_MASK); u32(inst.id); u32(mask); }
    propsById.set(inst.id, newProps);
  },
  // JS-side cleanup only. React calls this in the passive-effects phase, after the
  // commit's batch is flushed, once per fiber *and* its alternate, and never for text
  // instances; so it can't drive runtime disposal (see removeChild).
  detachDeletedInstance(inst) {
    if (inst.disposed) return;
    inst.disposed = true;
    propsById.delete(inst.id);
    stats.disposed++;
  },
  commitMount() {},
  resetTextContent() {},
  hideInstance: (inst) => { u8(OP.SET_PROPS); u32(inst.id); u16(1); str("hidden"); value(true); },
  unhideInstance: (inst) => { u8(OP.SET_PROPS); u32(inst.id); u16(1); str("hidden"); value(null); },
  hideTextInstance: (inst) => { u8(OP.SET_TEXT); u32(inst.id); str(""); },
  unhideTextInstance: (inst, text) => { u8(OP.SET_TEXT); u32(inst.id); str(text); },
  clearContainer() {},
  getPublicInstance: (inst) => inst,
  prepareForCommit: () => null,
  resetAfterCommit: flush,
  preparePortalMount() {},
  getInstanceFromNode: () => null,
  beforeActiveInstanceBlur() {},
  afterActiveInstanceBlur() {},
  prepareScopeUpdate() {},
  getInstanceFromScope: () => null,

  // Priorities (React 19 host-config contract).
  setCurrentUpdatePriority: (p) => { currentUpdatePriority = p; },
  getCurrentUpdatePriority: () => currentUpdatePriority,
  resolveUpdatePriority: () => currentUpdatePriority || DefaultEventPriority,
  resolveEventType: () => null,
  resolveEventTimeStamp: () => -1.1,
  trackSchedulerEvent() {},
  shouldAttemptEagerTransition: () => false,
  requestPostPaintCallback() {},

  // Suspensey commits: nothing in this POC suspends.
  maySuspendCommit: () => false,
  maySuspendCommitOnUpdate: () => false,
  maySuspendCommitInSyncRender: () => false,
  preloadInstance: () => true,
  startSuspendingCommit: () => null,
  suspendInstance() {},
  waitForCommitToBeReady: () => null,
  getSuspendedCommitReason: () => null,

  NotPendingTransition: null,
  HostTransitionContext: createContext(null),
  resetFormInstance() {},
  bindToConsole: (method, args) => Function.prototype.bind.apply(console[method], [console].concat(args)),
  extraDevToolsConfig: null,
};

const reconciler = Reconciler(config);

export function createRoot() {
  const container = { id: nextId++, type: "root" };
  u8(OP.CREATE); u32(container.id); u8(HOST.root);
  const onError = (kind) => (error) => console.error(`${kind}: ${error && error.stack ? error.stack : error}`);
  const root = reconciler.createContainer(
    container, ConcurrentRoot, null, false, null, "",
    onError("uncaught"), onError("caught"), onError("recoverable"), () => {},
  );
  return {
    container,
    render(element) { reconciler.updateContainer(element, root, null, null); },
    unmount() { reconciler.updateContainer(null, root, null, null); },
  };
}

// Rust -> JS event delivery (ARCHITECTURE §7.3). Runs the handler at discrete priority,
// like a click, so React flushes the update synchronously at the end of the event.
export function dispatch(nodeId, type) {
  const props = propsById.get(nodeId);
  if (type !== EVENT_PRESS || !props || typeof props.onPress !== "function") return 0;
  const prev = currentUpdatePriority;
  currentUpdatePriority = DiscreteEventPriority;
  try {
    props.onPress({ type: "press", target: nodeId, pointerType: "mouse" });
  } finally {
    currentUpdatePriority = prev;
  }
  reconciler.flushSyncWork();
  return 1;
}
