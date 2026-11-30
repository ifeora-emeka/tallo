#!/usr/bin/env python3
"""POC G automated check on Linux: inspect and operate the app over AT-SPI, the same
accessibility bus Orca uses. This proves the semantics reach the platform; it does not
replace listening with a real screen reader (see README checklist).

Usage: python3 -I atspi_check.py path/to/poc-g-accessibility
Temporarily enables the session's accessibility bus and restores the previous value.
"""
import subprocess
import sys
import time

import warnings

import gi

warnings.filterwarnings("ignore", category=DeprecationWarning)

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

BUS = ["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus"]


def a11y_enabled():
    out = subprocess.run(
        BUS + ["--method", "org.freedesktop.DBus.Properties.Get", "org.a11y.Status", "IsEnabled"],
        capture_output=True, text=True, check=True,
    ).stdout
    return "true" in out


def set_a11y(on):
    subprocess.run(
        BUS + ["--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled",
               "<true>" if on else "<false>"],
        capture_output=True, check=True,
    )


def walk(node, depth=0, out=None):
    out = [] if out is None else out
    out.append((depth, node))
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child is not None:
            walk(child, depth + 1, out)
    return out


def find_window():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app is None:
            continue
        for j in range(app.get_child_count()):
            w = app.get_child_at_index(j)
            if w is not None and w.get_name() == "Tallo accessibility test":
                return app, w
    return None, None


def by(nodes, role, name=None):
    for _, n in nodes:
        if n.get_role_name() == role and (name is None or n.get_name() == name):
            return n
    raise AssertionError(f"no {role!r} named {name!r}")


def text_of(node):
    # Interfaces are called as static functions on the accessible (current Atspi API).
    if node.get_text_iface() is None:
        return node.get_name()
    return Atspi.Text.get_text(node, 0, Atspi.Text.get_character_count(node))


def states(node):
    s = node.get_state_set()
    return {Atspi.StateType(v).value_nick for v in range(Atspi.StateType.LAST_DEFINED) if s.contains(v)}


def press(node):
    assert node.get_action_iface() is not None, f"{node.get_name()} exposes no action"
    n = Atspi.Action.get_n_actions(node)
    assert n > 0, f"{node.get_name()} exposes no action"
    names = [Atspi.Action.get_action_name(node, i) for i in range(n)]
    Atspi.Action.do_action(node, names.index("click") if "click" in names else 0)


def wait_for(cond, what, timeout=3.0):
    end = time.time() + timeout
    while time.time() < end:
        if cond():
            return
        time.sleep(0.05)
    raise AssertionError(f"timed out waiting for: {what}")


def main():
    exe = sys.argv[1]
    was_enabled = a11y_enabled()
    set_a11y(True)
    proc = subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    results = []

    def ok(msg):
        results.append(msg)
        print(f"  PASS  {msg}")

    try:
        Atspi.init()
        app, win = None, None
        end = time.time() + 10
        while time.time() < end and win is None:
            app, win = find_window()
            time.sleep(0.2)
        assert win is not None, "app window never appeared on the accessibility bus"
        ok(f"app is on the AT-SPI bus as {app.get_name()!r}, toolkit {app.get_toolkit_name()!r}")

        nodes = walk(win)
        print("\n  Accessibility tree as assistive technology sees it:")
        for depth, n in nodes:
            print(f"    {'  ' * depth}{n.get_role_name()}: {n.get_name()!r} {sorted(states(n) & {'focused', 'checked', 'selected', 'focusable', 'editable'})}")
        print()

        heading = by(nodes, "heading", "Accessibility test")
        ok("heading is exposed with its text")
        button = by(nodes, "button", "Increment")
        ok("button: role 'button', name 'Increment'")
        assert "focused" in states(button), "button should start focused"
        ok("button has keyboard focus at start")
        checkbox = by(nodes, "check box", "Enable notifications")
        ok("checkbox: role 'check box', name 'Enable notifications'")
        field = by(nodes, "entry", "Your name")
        ok("text field: role 'entry', name 'Your name'")
        listbox = by(nodes, "list box", "Fruits")
        items = [n for _, n in walk(listbox)[1:] if n.get_role_name() == "list item"]
        assert [i.get_name() for i in items] == ["Apple", "Banana", "Cherry", "Mango", "Orange"], items
        ok("list box 'Fruits' with 5 named items")

        count = next(n for _, n in nodes if "Count:" in (text_of(n) or ""))
        press(button)
        press(button)
        wait_for(lambda: text_of(count) == "Count: 2", "count to read 'Count: 2'")
        ok("pressing the button through AT-SPI updates the live count to 'Count: 2'")

        press(checkbox)
        wait_for(lambda: "checked" in states(checkbox), "checkbox to become checked")
        ok("activating the checkbox through AT-SPI checks it")

        if field.get_editable_text_iface() is not None:
            Atspi.EditableText.set_text_contents(field, "Grace")
            wait_for(lambda: text_of(field) == "Grace", "text field to contain 'Grace'")
            ok("setting the text field's value through AT-SPI works ('Grace')")
        else:
            print("  WARN  text field exposes no EditableText interface; value can't be set by AT")

        press(items[3])
        wait_for(lambda: "selected" in states(items[3]), "Mango to be selected")
        ok("choosing 'Mango' through AT-SPI selects it")
        wait_for(lambda: "focused" in states(items[3]), "Mango to take focus")
        ok("the selected list item takes keyboard focus")

        print(f"\n{len(results)} checks passed")
        return 0
    except Exception as e:  # report any failure, including AT-SPI errors, as a test failure
        print(f"  FAIL  {type(e).__name__}: {e}")
        return 1
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
        set_a11y(was_enabled)
        print(f"accessibility bus restored to IsEnabled={was_enabled}")


if __name__ == "__main__":
    sys.exit(main())
