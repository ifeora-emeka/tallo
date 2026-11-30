use std::sync::Once;

use crate::engine::{BRIDGE_JS, Engine, push_batch};

static INIT: Once = Once::new();

pub struct V8 {
    // The context must be released before the isolate drops.
    context: Option<v8::Global<v8::Context>>,
    isolate: v8::OwnedIsolate,
}

fn commit(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue<v8::Value>,
) {
    let arg = args.get(0);
    if let Ok(buf) = v8::Local::<v8::ArrayBuffer>::try_from(arg) {
        let store = buf.get_backing_store();
        push_batch(store.iter().map(std::cell::Cell::get).collect());
    } else {
        let msg = v8::String::new(scope, "__tallo_commit expects an ArrayBuffer").unwrap();
        let exc = v8::Exception::type_error(scope, msg);
        scope.throw_exception(exc);
    }
}

impl V8 {
    fn call_global(&mut self, name: &str, args: &[u32]) -> Result<u32, String> {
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
        let out = f
            .call(scope, recv, &argv)
            .ok_or_else(|| format!("v8: {name} threw"))?;
        Ok(out.uint32_value(scope).unwrap_or(0))
    }
}

impl Engine for V8 {
    const NAME: &'static str = "V8 (v8 crate 152; flags from POC_V8_FLAGS)";

    fn boot() -> Result<Self, String> {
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
        let global = {
            v8::scope!(let handle_scope, &mut isolate);
            let context = v8::Context::new(handle_scope, Default::default());
            let scope = &mut v8::ContextScope::new(handle_scope, context);
            let name = v8::String::new(scope, "__tallo_commit").ok_or("v8: string alloc")?;
            let f = v8::Function::new(scope, commit).ok_or("v8: function alloc")?;
            context.global(scope).set(scope, name.into(), f.into());
            let src = v8::String::new(scope, BRIDGE_JS).ok_or("v8: source alloc")?;
            let script = v8::Script::compile(scope, src, None).ok_or("v8: compile failed")?;
            script.run(scope).ok_or("v8: bridge script threw")?;
            v8::Global::new(scope, context)
        };
        Ok(Self {
            context: Some(global),
            isolate,
        })
    }

    fn build_tree(&mut self, rows: u32) -> Result<(), String> {
        self.call_global("buildTree", &[rows]).map(|_| ())
    }

    fn dispatch(&mut self, node_id: u32, event_type: u32) -> Result<u32, String> {
        self.call_global("__tallo_dispatch", &[node_id, event_type])
    }
}

impl Drop for V8 {
    fn drop(&mut self) {
        self.context.take();
    }
}
