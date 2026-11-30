// POC E: the minimal host environment React needs, provided by the runtime instead of a
// browser (FRAMEWORK-SPEC §11 lists the real globals). Timers are driven by Rust calling
// __tallo_tick(); there is no implicit event loop.
"use strict";
(function (g) {
  function fmt(args) {
    var out = [];
    for (var i = 0; i < args.length; i++) {
      var a = args[i];
      if (typeof a === "string") out.push(a);
      else if (a instanceof Error) out.push(a.stack || String(a));
      else { try { out.push(JSON.stringify(a)); } catch (e) { out.push(String(a)); } }
    }
    // Apply %s substitution, which React's dev warnings use.
    var s = out.shift() || "";
    s = s.replace(/%[sdio]/g, function () { return out.length ? out.shift() : ""; });
    return out.length ? s + " " + out.join(" ") : s;
  }
  g.console = {
    log: function () { __tallo_log(1, fmt(arguments)); },
    info: function () { __tallo_log(1, fmt(arguments)); },
    debug: function () { __tallo_log(1, fmt(arguments)); },
    warn: function () { __tallo_log(2, fmt(arguments)); },
    error: function () { __tallo_log(3, fmt(arguments)); },
  };

  var timers = [];
  var seq = 0;
  var clock = 0; // virtual ms; timers run in order of due time, without real waiting
  g.setTimeout = function (fn, ms) {
    var args = Array.prototype.slice.call(arguments, 2);
    var id = ++seq;
    timers.push({ id: id, at: clock + (ms > 0 ? ms : 0), fn: fn, args: args });
    return id;
  };
  g.clearTimeout = function (id) {
    for (var i = 0; i < timers.length; i++) if (timers[i].id === id) { timers.splice(i, 1); return; }
  };
  g.queueMicrotask = function (fn) { Promise.resolve().then(fn); };

  g.__tallo_pending = function () { return timers.length; };

  // Runs the earliest due timer (advancing virtual time); returns how many remain.
  g.__tallo_tick = function () {
    if (timers.length === 0) return 0;
    var best = 0;
    for (var i = 1; i < timers.length; i++) if (timers[i].at < timers[best].at) best = i;
    var t = timers.splice(best, 1)[0];
    if (t.at > clock) clock = t.at;
    t.fn.apply(undefined, t.args);
    return timers.length;
  };
})(globalThis);
