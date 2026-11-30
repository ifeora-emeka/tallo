use std::sync::Once;

use crate::engine::{Engine, push_batch, push_log};

static INIT: Once = Once::new();

pub struct V8 {
    // The context must be released before the isolate drops.
    context: Option<v8::Global<v8::Context>>,
    isolate: v8::OwnedIsolate,
}

fn throw(scope: &mut v8::PinScope, msg: &str) {
    if let Some(msg) = v8::String::new(scope, msg) {
        let exc = v8::Exception::type_error(scope, msg);
        scope.throw_exception(exc);
    }
}

fn commit(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue<v8::Value>,
) {
    match v8::Local::<v8::ArrayBuffer>::try_from(args.get(0)) {
        Ok(buf) => {
            let store = buf.get_backing_store();
            push_batch(store.iter().map(std::cell::Cell::get).collect());
        }
        Err(_) => throw(scope, "__tallo_commit expects an ArrayBuffer"),
    }
}

fn log(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue<v8::Value>,
) {
    let level = args.get(0).uint32_value(scope).unwrap_or(1);
    let msg = args.get(1).to_rust_string_lossy(scope);
    push_log(level, msg);
}

fn install(
    scope: &mut v8::PinScope,
    global: v8::Local<v8::Object>,
    name: &str,
    f: impl v8::MapFnTo<v8::FunctionCallback>,
) -> Result<(), String> {
    let key = v8::String::new(scope, name).ok_or("v8: string alloc")?;
    let f = v8::Function::new(scope, f).ok_or("v8: function alloc")?;
    global.set(scope, key.into(), f.into());
    Ok(())
}

/// Formats the pending exception of a TryCatch scope (a macro, because the scope type is unnameable).
macro_rules! caught {
    ($tc:ident, $what:expr) => {{
        let msg = $tc
            .message()
            .map(|m| m.get($tc).to_rust_string_lossy($tc))
            .unwrap_or_else(|| "unknown error".into());
        let stack = $tc
            .stack_trace()
            .map(|s| s.to_rust_string_lossy($tc))
            .unwrap_or_default();
        format!("v8: {}: {msg}\n{stack}", $what)
    }};
}

impl Engine for V8 {
    const NAME: &'static str = "V8 (v8 crate 152; flags from POC_V8_FLAGS)";

    fn boot(scripts: &[(&str, &str)]) -> Result<Self, String> {
        INIT.call_once(|| {
            // e.g. POC_V8_FLAGS=--jitless approximates iOS, where JIT is not allowed.
            if let Ok(flags) = std::env::var("POC_V8_FLAGS") {
                v8::V8::set_flags_from_string(&flags);
            }
            let platform = v8::new_default_platform(0, false).make_shared();
            v8::V8::initialize_platform(platform);
            v8::V8::initialize();
        });
        let mut isolate = v8::Isolate::new(v8::CreateParams::default());
        isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        let global = {
            v8::scope!(let handle_scope, &mut isolate);
            let context = v8::Context::new(handle_scope, Default::default());
            let scope = &mut v8::ContextScope::new(handle_scope, context);
            let g = context.global(scope);
            install(scope, g, "__tallo_commit", commit)?;
            install(scope, g, "__tallo_log", log)?;
            for (name, src) in scripts {
                v8::tc_scope!(let tc, scope);
                let src = v8::String::new(tc, src).ok_or("v8: source alloc")?;
                let origin_name = v8::String::new(tc, name).ok_or("v8: string alloc")?;
                let origin = v8::ScriptOrigin::new(
                    tc,
                    origin_name.into(),
                    0,
                    0,
                    false,
                    0,
                    None,
                    false,
                    false,
                    false,
                    None,
                );
                let Some(script) = v8::Script::compile(tc, src, Some(&origin)) else {
                    return Err(caught!(tc, format!("compiling {name}")));
                };
                if script.run(tc).is_none() {
                    return Err(caught!(tc, format!("evaluating {name}")));
                }
            }
            v8::Global::new(scope, context)
        };
        Ok(Self {
            context: Some(global),
            isolate,
        })
    }

    fn call(&mut self, name: &str, args: &[u32]) -> Result<u32, String> {
        let context = self.context.as_ref().ok_or("v8: no context")?;
        v8::scope!(let handle_scope, &mut self.isolate);
        let context = v8::Local::new(handle_scope, context);
        let scope = &mut v8::ContextScope::new(handle_scope, context);
        let key = v8::String::new(scope, name).ok_or("v8: string alloc")?;
        let f = context
            .global(scope)
            .get(scope, key.into())
            .ok_or("v8: missing global")?;
        let f = v8::Local::<v8::Function>::try_from(f)
            .map_err(|_| format!("v8: {name} is not a function"))?;
        let argv: Vec<v8::Local<v8::Value>> = args
            .iter()
            .map(|&a| v8::Integer::new_from_unsigned(scope, a).into())
            .collect();
        let recv = v8::undefined(scope).into();
        v8::tc_scope!(let tc, scope);
        let Some(out) = f.call(tc, recv, &argv) else {
            return Err(caught!(tc, format!("{name} threw")));
        };
        Ok(out.uint32_value(tc).unwrap_or(0))
    }

    fn run_jobs(&mut self) -> Result<(), String> {
        self.isolate.perform_microtask_checkpoint();
        Ok(())
    }
}

impl Drop for V8 {
    fn drop(&mut self) {
        self.context.take();
    }
}
