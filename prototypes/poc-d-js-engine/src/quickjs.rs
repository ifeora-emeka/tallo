use rquickjs::{ArrayBuffer, CatchResultExt, Context, Function, Runtime};

use crate::engine::{Engine, push_batch, push_log};

pub struct QuickJs {
    // Field order matters: the context must drop before the runtime.
    ctx: Context,
    _rt: Runtime,
}

impl Engine for QuickJs {
    const NAME: &'static str = "QuickJS-ng (rquickjs 0.15)";

    fn boot(scripts: &[(&str, &str)]) -> Result<Self, String> {
        let rt = Runtime::new().map_err(|e| format!("quickjs: {e}"))?;
        // React's dev build recurses deeply on large trees.
        rt.set_max_stack_size(8 * 1024 * 1024);
        let ctx = Context::full(&rt).map_err(|e| format!("quickjs: {e}"))?;
        ctx.with(|ctx| -> Result<(), String> {
            let install = || -> rquickjs::Result<()> {
                let commit = Function::new(ctx.clone(), |buf: ArrayBuffer| {
                    // SAFETY: the slice is copied immediately and no JS runs while it is alive.
                    if let Some(bytes) = unsafe { buf.as_bytes() } {
                        push_batch(bytes.to_vec());
                    }
                })?;
                ctx.globals().set("__tallo_commit", commit)?;
                let log =
                    Function::new(ctx.clone(), |level: u32, msg: String| push_log(level, msg))?;
                ctx.globals().set("__tallo_log", log)
            };
            install().map_err(|e| format!("quickjs: {e}"))?;
            for (name, src) in scripts {
                ctx.eval::<(), _>(*src)
                    .catch(&ctx)
                    .map_err(|e| format!("quickjs: evaluating {name}: {e}"))?;
            }
            Ok(())
        })?;
        Ok(Self { ctx, _rt: rt })
    }

    fn call(&mut self, name: &str, args: &[u32]) -> Result<u32, String> {
        self.ctx.with(|ctx| {
            let f: Function = ctx
                .globals()
                .get(name)
                .map_err(|e| format!("quickjs: global {name}: {e}"))?;
            let out: rquickjs::Value = match args {
                [] => f.call(()),
                [a] => f.call((*a,)),
                [a, b] => f.call((*a, *b)),
                _ => return Err("quickjs: at most 2 args supported".to_string()),
            }
            .catch(&ctx)
            .map_err(|e| format!("quickjs: {name} threw: {e}"))?;
            Ok(out.as_number().map_or(0, |n| n as u32))
        })
    }

    fn run_jobs(&mut self) -> Result<(), String> {
        self.ctx
            .with(|ctx| ctx.drain_jobs())
            .map_err(|e| format!("quickjs: job failed: {e}"))
    }
}
