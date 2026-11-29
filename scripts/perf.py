#!/usr/bin/env python3
"""Frame rate cost of the overlay: one client at a time, uncapped (no vsync, max fps), measured with the overlay
closed, with a floating panel open and with a panel docked. Run on the test machine (see remote-smoke.sh):

  scripts/perf.py                                   # 26.3 with OpenGL and with Vulkan
  scripts/perf.py --clients 1.21.11,26.3,26.3-vulkan --skip-build

Each figure is the median of Minecraft's fps counter sampled every second for --seconds. Needs what smoke.py needs.
"""
import argparse, json, os, re, statistics, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FABRIC = os.path.join(ROOT, "fabric")
PHASES = [
    ("closed", []),
    ("floating", ["key 74", "open demo:main"]),
    ("docked", ["open dash:perf"]),
]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--clients", default="26.3,26.3-vulkan", help="versions; -vulkan for Minecraft's Vulkan renderer")
    ap.add_argument("--fleet-py", default=os.environ.get("FLEET_PY", os.path.expanduser("~/code/mc-inspector-fleet/scripts/fleet.py")))
    ap.add_argument("--worlds", default=os.path.expanduser("~/fleet-worlds"))
    ap.add_argument("--dir", default=os.path.expanduser("~/fleet/perf"))
    ap.add_argument("--seconds", type=int, default=8, help="sampling time per phase")
    ap.add_argument("--skip-build", action="store_true")
    a = ap.parse_args()
    clients = [c for c in a.clients.split(",") if c]
    os.makedirs(a.dir, exist_ok=True)
    fl = [sys.executable, a.fleet_py, "--dir", a.dir]
    opts = os.path.join(a.dir, "perf-options.txt")
    with open(opts, "w") as f:
        f.write("renderDistance:8\nsimulationDistance:5\nenableVsync:false\nmaxFps:260\nnarrator:0\n"
                "realmsNotifications:false\nmenuBackgroundBlurriness:0\ninactivityFpsLimit:\"minimized\"\n")
    if not a.skip_build:
        vs = sorted({c.split("-")[0] for c in clients})
        if subprocess.call(fl + ["prepare", "--project", FABRIC] + [":" + v for v in vs]) != 0:
            sys.exit("build failed")
    rows = []
    for c in clients:
        v, vulkan = c.split("-")[0], c.endswith("-vulkan")
        subprocess.call(fl + ["stop"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if os.path.exists(os.path.join(a.dir, "fleet.json")):
            os.remove(os.path.join(a.dir, "fleet.json"))
        cmd = fl + ["launch", "--count", "1", "--loom", os.path.join(FABRIC, "versions", v),
                    "--world", os.path.join(a.worlds, v, "New World"), "--options", opts,
                    "--vm=-Dpanellib.gpui.driver={dir}/driver.txt"]
        if tuple(int(x) for x in v.split(".")) >= (26, 3):
            cmd += ["--arg=--graphicsBackend", "--arg=" + ("vulkan" if vulkan else "opengl")]
        subprocess.call(cmd, stdout=subprocess.DEVNULL)
        inst = json.load(open(os.path.join(a.dir, "fleet.json")))["instances"][0]
        log = os.path.join(inst["dir"], "client.log")
        drv = os.path.join(inst["dir"], "driver.txt")
        open(drv, "w").close()
        end = time.time() + 300
        while time.time() < end and " joined the game" not in open(log, errors="replace").read():
            subprocess.call(fl + ["tile"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            time.sleep(1)
        time.sleep(8)   # chunks load, frame rate settles
        row = [c]
        for name, cmds in PHASES:
            with open(drv, "a") as f:
                f.write("".join(x + "\n" for x in cmds))
            time.sleep(3)
            n0 = len(re.findall(r"\[driver\] state: ", open(log, errors="replace").read()))
            for _ in range(a.seconds):
                with open(drv, "a") as f:
                    f.write("state\n")
                time.sleep(1)
            time.sleep(1)
            states = [json.loads(s) for s in re.findall(r"\[driver\] state: (\{.*)", open(log, errors="replace").read())[n0:]]
            fps = [s["fps"] for s in states]
            row.append(statistics.median(fps) if fps else None)
            if name == "closed" and states:
                row[0] = "%s (%s)" % (c, states[-1].get("renderer"))
        rows.append(row)
        subprocess.call(fl + ["stop"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(2)
    print("\n%-24s %9s %9s %9s" % ("client", "closed", "floating", "docked"))
    for r in rows:
        print("%-24s " % r[0] + " ".join("%9s" % ("-" if x is None else "%.0f" % x) for x in r[1:]))


if __name__ == "__main__":
    main()
