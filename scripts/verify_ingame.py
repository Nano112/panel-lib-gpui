#!/usr/bin/python3
"""End-to-end in-game verification of the GPUI overlay via MC-Inspector (no manual steps).

Prereqs: dev client running (cd fabric && ./gradlew runClient) with MC-Inspector >= 0.1.2 (synthetic-input
isolation), player in a world. Run: /usr/bin/python3 scripts/verify_ingame.py [screenshot_dir]
Exit code 0 when every check passes.
"""
import json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mci import call

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
results = []

def check(name, ok, info=""):
    results.append(ok)
    print("%s %s%s" % ("PASS" if ok else "FAIL", name, ("  [%s]" % (info,)) if info != "" else ""))

def js(code):
    r = call("exec_script", {"code": code})
    try:
        return json.loads(r)["result"]
    except Exception:
        return r

def state():
    return json.loads(js("String(Packages.dev.harrison.panellibgpui.PanelLibGpui.debugState())"))

def demo():
    return json.loads(js("var D=Packages.dev.harrison.panellibgpui.demo.DemoState.INSTANCE;"
                         "JSON.stringify({counter:D.counter, showPlayer:D.showPlayer, name:String(D.name), submitted:String(D.submitted)})"))

def mc_state():
    return json.loads(call("get_state", {}))

def click(x, y):
    call("mouse_click", {"x": x, "y": y}); time.sleep(0.25)

def key(k):
    call("press_key", {"key": k}); time.sleep(0.3)

def shot(name):
    call("screenshot", {"scale": 0.5}, os.path.join(OUT, name))

# ---- reset to a known state ----
js("Packages.dev.harrison.panellibgpui.demo.DemoState.INSTANCE.counter = 0; "
   "Packages.dev.harrison.panellibgpui.demo.DemoState.INSTANCE.name = ''; "
   "Packages.dev.harrison.panellibgpui.demo.DemoState.INSTANCE.submitted = ''; "
   "Packages.dev.harrison.panellibgpui.demo.DemoState.INSTANCE.showPlayer = true; 'ok'")
API = "var A=Packages.dev.harrison.panellibgpui.PanelLibGpui.api();"
js(API + "A.closeAllPanels(); A.closeOverlay(); A.panel('demo:main').close(); A.panel('demo:second').close(); A.setAccent('#5b8def'); 'ok'")
time.sleep(0.5)

def wait_for(pred, timeout=3.0):
    end = time.time() + timeout
    while time.time() < end:
        s = state()
        if pred(s): return s
        time.sleep(0.15)
    return state()

s = wait_for(lambda s: not s["visible"])
check("native host initialised", isinstance(s["native"], dict) and s["native"].get("state") != "failed")

key("j")
check("J opens the overlay (toolbar only)", wait_for(lambda s: s["visible"] and s["focused"])["visible"])
check("overlay releases the mouse", not mc_state()["window"]["mouseGrabbed"])
click(100, 15)
check("toolbar menu opens", state()["native"]["openMenu"] == "demo")
click(140, 46)
s = state()
check("menu item opens the demo panel", s["panels"]["demo:main"])
px, py = s["native"]["positions"]["demo:main"]
# Panels keep their position for the session: drag the title bar back to a known spot first.
INJ = "var I=Packages.dev.harrison.mcinspector.input.InputInjector.INSTANCE;"
js(INJ + "I.mouseMove(%f,%f); 'm'" % (px + 102, py + 15)); time.sleep(0.2)
js(INJ + "I.mouseDown(0,0); 'd'"); time.sleep(0.15)
for (x, y) in [(300, 200), (150, 69)]:
    call("mouse_move", {"x": x, "y": y}); time.sleep(0.15)
js(INJ + "I.mouseUp(0,0); 'u'"); time.sleep(0.3)
px, py = state()["native"]["positions"]["demo:main"]
check("dragging the title bar moves the panel", abs(px - 48) < 2 and abs(py - 54) < 2, (px, py))
GAME = (650, 300)   # a point on the game area, clear of the panel
shot("verify_1_panel.png")

for _ in range(3):
    click(px + 49, py + 133)
time.sleep(0.3)
check("Button clicks reach Kotlin handlers", demo()["counter"] == 3, demo()["counter"])
click(px + 18, py + 200)
check("Checkbox toggles Kotlin state", demo()["showPlayer"] is False)
click(px + 18, py + 200)
click(px + 152, py + 283)
check("Input focus -> wantsKeyboard", state()["native"]["wantsKeyboard"])
call("type_text", {"text": "hello gpui e"}); time.sleep(0.4)
check("typed text reaches the Input", demo()["name"] == "hello gpui e", demo()["name"])
check("keys are captured while typing (no inventory)", mc_state()["screen"] is None)
key("backspace"); key("backspace"); key("enter")
d = demo()
check("backspace + enter (submit)", d["name"] == "hello gpui" and d["submitted"] == "hello gpui", d)

slot = lambda: js("player.getInventory().getSelectedSlot()")
s0 = slot(); call("mouse_scroll", {"x": GAME[0], "y": GAME[1], "dy": -1}); time.sleep(0.3); s1 = slot()
check("scroll over the game passes through", s0 != s1, "%s->%s" % (s0, s1))
call("mouse_scroll", {"x": px + 100, "y": py + 150, "dy": -1}); time.sleep(0.3)
check("scroll over a panel is captured", slot() == s1)

click(px + 126, py + 133)
check("confirm modal opens", state()["modal"])
shot("verify_2_modal.png")
key("escape")
check("Esc dismisses the modal first", not state()["modal"] and state()["panels"]["demo:main"])

click(*GAME)
s = state()
check("click on the game -> game focus, overlay stays", s["gameFocus"] and s["visible"])
check("game focus grabs the mouse", mc_state()["window"]["mouseGrabbed"])
key("escape")
s = state()
check("Esc leaves game focus (no pause screen)", not s["gameFocus"] and s["focused"] and mc_state()["screen"] is None)
key("escape")
check("Esc closes the top panel", not state()["panels"]["demo:main"])
key("escape")
check("Esc with no panels hides the overlay", not state()["visible"] and mc_state()["screen"] is None)

# mouseGrabbed alone is not enough: MC-Inspector's soft grab sets it while leaving the OS cursor free for a few
# seconds after injected input. The real GLFW cursor must end up locked (DISABLED) once that window passes.
GLFW_MODE = ("var G=Packages.org.lwjgl.glfw.GLFW; "
             "String(G.glfwGetInputMode(mc.getWindow().handle(), G.GLFW_CURSOR) == G.GLFW_CURSOR_DISABLED)")
locked, end = False, time.time() + 12
while time.time() < end and not locked:
    locked = str(js(GLFW_MODE)) == "true"
    if not locked: time.sleep(0.5)
check("after exit the OS cursor is really locked (GLFW DISABLED)", locked and mc_state()["window"]["mouseGrabbed"])

print("\n%d/%d checks passed" % (sum(results), len(results)))
sys.exit(0 if all(results) else 1)
