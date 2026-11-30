//! POC D pass condition (part): "DevTools breakpoint works with the chosen engine".
//! Drives V8's inspector over the Chrome DevTools Protocol in-process: enable the
//! debugger, set a breakpoint by URL and line, run a script, and check V8 pauses there
//! and resumes. The WebSocket transport Chrome DevTools connects through is not part of
//! this test (see README).
#![cfg(feature = "v8")]

use std::cell::RefCell;
use std::rc::Rc;

use v8::inspector::*;

#[derive(Default)]
struct Shared {
    session: Option<V8InspectorSession>,
    notifications: Vec<String>,
    responses: Vec<String>,
    pauses: usize,
}

type State = Rc<RefCell<Shared>>;

fn send(state: &State, msg: &str) {
    // Take the session out so a re-entrant callback can't double-borrow the RefCell.
    let session = state.borrow_mut().session.take();
    if let Some(s) = &session {
        s.dispatch_protocol_message(StringView::from(msg.as_bytes()));
    }
    state.borrow_mut().session = session;
}

struct Client(State);
impl V8InspectorClientImpl for Client {
    // Called synchronously when V8 pauses; a real runtime pumps DevTools messages here.
    fn run_message_loop_on_pause(&self, _group: i32) {
        self.0.borrow_mut().pauses += 1;
        send(&self.0, r#"{"id":100,"method":"Debugger.resume"}"#);
    }
    fn quit_message_loop_on_pause(&self) {}
    fn run_if_waiting_for_debugger(&self, _group: i32) {}
}

struct Chan(State);
impl ChannelImpl for Chan {
    fn send_response(&self, _call_id: i32, message: v8::UniquePtr<StringBuffer>) {
        let m = message.unwrap();
        self.0.borrow_mut().responses.push(m.string().to_string());
    }
    fn send_notification(&self, message: v8::UniquePtr<StringBuffer>) {
        let m = message.unwrap();
        self.0
            .borrow_mut()
            .notifications
            .push(m.string().to_string());
    }
    fn flush_protocol_notifications(&self) {}
}

#[test]
fn breakpoint_pauses_and_resumes() {
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();

    let isolate = &mut v8::Isolate::new(Default::default());
    let state: State = Rc::default();
    let inspector = V8Inspector::create(
        isolate,
        V8InspectorClient::new(Box::new(Client(state.clone()))),
    );

    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    inspector.context_created(
        context,
        1,
        StringView::from(&b"poc"[..]),
        StringView::from(&b""[..]),
    );
    let session = inspector.connect(
        1,
        Channel::new(Box::new(Chan(state.clone()))),
        StringView::from(&b"{}"[..]),
        V8InspectorClientTrustLevel::FullyTrusted,
    );
    state.borrow_mut().session = Some(session);

    send(&state, r#"{"id":1,"method":"Debugger.enable"}"#);
    send(
        &state,
        r#"{"id":2,"method":"Debugger.setBreakpointByUrl","params":{"url":"app.js","lineNumber":2}}"#,
    );

    let src = "function add(a, b) {\n  const sum = a + b;\n  return sum;\n}\nadd(2, 3);\n";
    let code = v8::String::new(scope, src).unwrap();
    let name = v8::String::new(scope, "app.js").unwrap();
    let origin = v8::ScriptOrigin::new(
        scope,
        name.into(),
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
    let script = v8::Script::compile(scope, code, Some(&origin)).unwrap();
    let result = script.run(scope).unwrap();
    assert_eq!(
        result.int32_value(scope),
        Some(5),
        "script completes after resume"
    );

    let s = state.borrow();
    assert_eq!(s.pauses, 1, "paused exactly once");
    let set_bp = s
        .responses
        .iter()
        .find(|r| r.contains(r#""id":2"#))
        .expect("setBreakpoint response");
    assert!(
        set_bp.contains("breakpointId"),
        "breakpoint registered: {set_bp}"
    );
    let paused = s
        .notifications
        .iter()
        .find(|n| n.contains("Debugger.paused"))
        .expect("Debugger.paused notification");
    assert!(
        paused.contains(r#""lineNumber":2"#),
        "paused on line 3 (0-based 2): {paused}"
    );
    assert!(
        paused.contains(r#""functionName":"add""#),
        "paused inside add(): {paused}"
    );
    assert!(
        paused.contains("hitBreakpoints"),
        "pause was caused by our breakpoint"
    );
    drop(s);
    state.borrow_mut().session.take();
    inspector.context_destroyed(context);
}
