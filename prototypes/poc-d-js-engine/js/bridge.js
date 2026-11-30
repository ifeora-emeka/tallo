// POC D: minimal mutation encoder modelled on docs/ARCHITECTURE.md §7.3.
// Plain ES2020, no TextEncoder or other host APIs, so every engine runs it unchanged.
"use strict";

var OP_CREATE = 1, OP_CREATE_TEXT = 2, OP_APPEND_CHILD = 3, OP_COMMIT = 255;
var HOST_ROOT = 0, HOST_BOX = 1;

function Encoder(capacity) {
  this.buf = new ArrayBuffer(capacity);
  this.view = new DataView(this.buf);
  this.bytes = new Uint8Array(this.buf);
  this.len = 0;
}
Encoder.prototype.ensure = function (n) {
  if (this.len + n <= this.buf.byteLength) return;
  var cap = this.buf.byteLength * 2;
  while (cap < this.len + n) cap *= 2;
  var next = new ArrayBuffer(cap);
  new Uint8Array(next).set(this.bytes.subarray(0, this.len));
  this.buf = next;
  this.view = new DataView(next);
  this.bytes = new Uint8Array(next);
};
Encoder.prototype.u8 = function (v) { this.ensure(1); this.bytes[this.len++] = v; };
Encoder.prototype.u32 = function (v) { this.ensure(4); this.view.setUint32(this.len, v, true); this.len += 4; };
// UTF-8 encode with a length prefix; JS strings are UTF-16, the runtime stores UTF-8.
Encoder.prototype.str = function (s) {
  var start = this.len;
  this.u32(0);
  for (var i = 0; i < s.length; i++) {
    var c = s.charCodeAt(i);
    if (c >= 0xd800 && c < 0xdc00 && i + 1 < s.length) {
      var d = s.charCodeAt(i + 1);
      if (d >= 0xdc00 && d < 0xe000) { c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00); i++; }
    }
    if (c < 0x80) this.u8(c);
    else if (c < 0x800) { this.u8(0xc0 | (c >> 6)); this.u8(0x80 | (c & 63)); }
    else if (c < 0x10000) { this.u8(0xe0 | (c >> 12)); this.u8(0x80 | ((c >> 6) & 63)); this.u8(0x80 | (c & 63)); }
    else { this.u8(0xf0 | (c >> 18)); this.u8(0x80 | ((c >> 12) & 63)); this.u8(0x80 | ((c >> 6) & 63)); this.u8(0x80 | (c & 63)); }
  }
  this.view.setUint32(start, this.len - start - 4, true);
};
Encoder.prototype.finish = function () { return this.buf.slice(0, this.len); };

var nextId = 1;
var commitId = 0;
var handlers = new Map();
var pressCount = 0;

// One "commit": a root plus `rows` boxes, each containing a text node.
// Roughly what a first render of a `rows`-item list sends across the bridge.
function buildTree(rows) {
  var enc = new Encoder(64 * 1024);
  var root = nextId++;
  enc.u8(OP_CREATE); enc.u32(root); enc.u8(HOST_ROOT);
  for (var i = 0; i < rows; i++) {
    var row = nextId++, text = nextId++;
    enc.u8(OP_CREATE); enc.u32(row); enc.u8(HOST_BOX);
    enc.u8(OP_CREATE_TEXT); enc.u32(text); enc.str("Row " + i + " · élément ✓");
    enc.u8(OP_APPEND_CHILD); enc.u32(row); enc.u32(text);
    enc.u8(OP_APPEND_CHILD); enc.u32(root); enc.u32(row);
    handlers.set(row, function () { pressCount++; });
  }
  enc.u8(OP_COMMIT); enc.u32(++commitId);
  __tallo_commit(enc.finish());
  return root;
}

// Rust -> JS event delivery; handlers stay in JS (ARCHITECTURE §7.3).
function __tallo_dispatch(nodeId, type) {
  var h = handlers.get(nodeId);
  if (h !== undefined && type === 1) h();
  return pressCount;
}

// ---- Optimised encoder (POC D follow-up): same wire format, written for interpreters. ----
// Module-level buffer and cursor, manual little-endian writes, no per-byte method calls,
// ASCII fast path for strings, buffer reused across commits.
var fbuf = new Uint8Array(1 << 20);
var fpos = 0;

function fgrow(n) {
  if (fpos + n <= fbuf.length) return;
  var cap = fbuf.length * 2;
  while (cap < fpos + n) cap *= 2;
  var next = new Uint8Array(cap);
  next.set(fbuf.subarray(0, fpos));
  fbuf = next;
}
function fu32(v) {
  fbuf[fpos] = v & 255; fbuf[fpos + 1] = (v >>> 8) & 255;
  fbuf[fpos + 2] = (v >>> 16) & 255; fbuf[fpos + 3] = v >>> 24;
  fpos += 4;
}
function fstr(s) {
  var n = s.length;
  fgrow(4 + n * 3);
  var lenAt = fpos;
  fpos += 4;
  var p = fpos, b = fbuf;
  for (var i = 0; i < n; i++) {
    var c = s.charCodeAt(i);
    if (c < 0x80) { b[p++] = c; continue; }
    if (c >= 0xd800 && c < 0xdc00 && i + 1 < n) {
      var d = s.charCodeAt(i + 1);
      if (d >= 0xdc00 && d < 0xe000) {
        c = 0x10000 + ((c - 0xd800) << 10) + (d - 0xdc00); i++;
        b[p++] = 0xf0 | (c >> 18); b[p++] = 0x80 | ((c >> 12) & 63);
        b[p++] = 0x80 | ((c >> 6) & 63); b[p++] = 0x80 | (c & 63);
        continue;
      }
    }
    if (c < 0x800) { b[p++] = 0xc0 | (c >> 6); b[p++] = 0x80 | (c & 63); }
    else { b[p++] = 0xe0 | (c >> 12); b[p++] = 0x80 | ((c >> 6) & 63); b[p++] = 0x80 | (c & 63); }
  }
  var len = p - fpos;
  fpos = lenAt; fu32(len); fpos = p;
}

function buildTreeFast(rows) {
  fpos = 0;
  var root = nextId++;
  fgrow(6); fbuf[fpos++] = OP_CREATE; fu32(root); fbuf[fpos++] = HOST_ROOT;
  for (var i = 0; i < rows; i++) {
    var row = nextId++, text = nextId++;
    fgrow(32);
    fbuf[fpos++] = OP_CREATE; fu32(row); fbuf[fpos++] = HOST_BOX;
    fbuf[fpos++] = OP_CREATE_TEXT; fu32(text);
    fstr("Row " + i + " · élément ✓");
    fgrow(18);
    fbuf[fpos++] = OP_APPEND_CHILD; fu32(row); fu32(text);
    fbuf[fpos++] = OP_APPEND_CHILD; fu32(root); fu32(row);
    handlers.set(row, function () { pressCount++; });
  }
  fgrow(5); fbuf[fpos++] = OP_COMMIT; fu32(++commitId);
  __tallo_commit(fbuf.buffer.slice(0, fpos));
  return root;
}
