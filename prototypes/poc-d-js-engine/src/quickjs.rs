use rquickjs::{ArrayBuffer, Context, Function, Runtime};

use crate::engine::{BRIDGE_JS, Engine, push_batch};

pub struct QuickJs {
    // Field order matters: the context must drop before the runtime.
    ctx: Context,
    _rt: Runtime,
}

fn err(e: rquickjs::Error) -> String {
    format!("quickjs: {e}")
}

impl Engine for QuickJs {
    const NAME: &'static str = "QuickJS-ng (rquickjs 0.15)";

    fn boot() -> Result<Self, String> {
        let rt = Runtime::new().map_err(err)?;
        let ctx = Context::full(&rt).map_err(err)?;
        ctx.with(|ctx| -> rquickjs::Result<()> {
            let commit = Function::new(ctx.clone(), |buf: ArrayBuffer| {
                // SAFETY: the slice is copied immediately and no JS runs while it is alive.
                if let Some(bytes) = unsafe { buf.as_bytes() } {
                    push_batch(bytes.to_vec());
                }
            })?;
            ctx.globals().set("__tallo_commit", commit)?;
            ctx.eval::<(), _>(BRIDGE_JS)
        })
        .map_err(err)?;
        Ok(Self { ctx, _rt: rt })
    }

    fn build_tree(&mut self, rows: u32) -> Result<(), String> {
        self.ctx
            .with(|ctx| {
                let f: Function = ctx.globals().get("buildTree")?;
                f.call::<_, u32>((rows,)).map(|_| ())
            })
            .map_err(err)
    }

    fn dispatch(&mut self, node_id: u32, event_type: u32) -> Result<u32, String> {
        self.ctx
            .with(|ctx| {
                let f: Function = ctx.globals().get("__tallo_dispatch")?;
                f.call::<_, u32>((node_id, event_type))
            })
            .map_err(err)
    }
}
