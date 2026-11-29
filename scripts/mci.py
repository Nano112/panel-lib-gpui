#!/usr/bin/python3
"""Tiny MC-Inspector MCP client (streamable HTTP) for agent-driven in-game verification.

Usage:
  mci.py <tool> '<json args>' [--out image.png]
  mci.py wait            # wait until the MCP host answers
Screenshot images are written to --out (default ./mci_shot.png); text content is printed.
"""
import base64, json, sys, time, urllib.request, urllib.error

URL = "http://127.0.0.1:38271/mcp"

def post(payload, session=None):
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
    if session:
        headers["Mcp-Session-Id"] = session
    req = urllib.request.Request(URL, data=json.dumps(payload).encode(), headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=120) as r:
        sid = r.headers.get("Mcp-Session-Id") or session
        body = r.read().decode("utf-8", "replace")
        ctype = r.headers.get("Content-Type", "")
    if "text/event-stream" in ctype:
        msgs = [json.loads(l[5:].strip()) for l in body.splitlines() if l.startswith("data:") and l[5:].strip()]
        return (msgs[-1] if msgs else None), sid
    return (json.loads(body) if body.strip() else None), sid

def session():
    res, sid = post({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "verify", "version": "1"}}})
    try:
        post({"jsonrpc": "2.0", "method": "notifications/initialized"}, sid)
    except Exception:
        pass
    return sid

def call(tool, args, out=None):
    sid = session()
    res, _ = post({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool, "arguments": args}}, sid)
    if res is None:
        return ""
    if "error" in res:
        return "ERROR " + json.dumps(res["error"])
    texts = []
    for c in res.get("result", {}).get("content", []):
        if c.get("type") == "text":
            texts.append(c["text"])
        elif c.get("type") == "image":
            path = out or "mci_shot.png"
            with open(path, "wb") as f:
                f.write(base64.b64decode(c["data"]))
            texts.append("[image saved to %s]" % path)
    if res.get("result", {}).get("isError"):
        texts.insert(0, "TOOL_ERROR")
    return "\n".join(texts)

if __name__ == "__main__":
    if sys.argv[1] == "wait":
        deadline = time.time() + float(sys.argv[2] if len(sys.argv) > 2 else 600)
        while time.time() < deadline:
            try:
                session(); print("ready"); sys.exit(0)
            except Exception:
                time.sleep(3)
        print("timeout"); sys.exit(1)
    tool = sys.argv[1]
    args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
    out = sys.argv[sys.argv.index("--out") + 1] if "--out" in sys.argv else None
    print(call(tool, args, out))
