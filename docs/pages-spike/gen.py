"""Ask a model to write each brief's page; record time, tokens, cost. usage: python gen.py <model> <effort|-> [ids...]"""
import json, re, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
HERE = Path(__file__).resolve().parent
model, effort = sys.argv[1], sys.argv[2]
only = set(sys.argv[3:])
briefs = [b for b in json.loads((HERE / "briefs.json").read_text("utf-8")) if not only or b["id"] in only]
tag = f"{model}-{effort}"

def run(b):
    msg = f"Request: {b['brief']}\n\npage.data will be:\n```json\n{json.dumps(b['data'], ensure_ascii=False)}\n```"
    cmd = ["claude", "-p", "--model", model, "--tools", "", "--setting-sources", "", "--strict-mcp-config",
           "--no-session-persistence", "--system-prompt-file", str(HERE / "sys.md"), "--output-format", "json"]
    if effort != "-": cmd += ["--effort", effort]
    t = time.time()
    p = subprocess.run(cmd, input=msg, capture_output=True, text=True, encoding="utf-8", shell=False)
    dt = time.time() - t
    out = {"id": b["id"], "secs": round(dt, 1), "rc": p.returncode}
    try:
        j = json.loads(p.stdout)
        text = j.get("result", "")
        u = j.get("usage", {})
        out.update(cost=j.get("total_cost_usd"), out_tokens=u.get("output_tokens"), api_ms=j.get("duration_api_ms"))
    except Exception:
        text = p.stdout; out["stderr"] = p.stderr[-400:]
    m = re.search(r"```html\s*\n(.*?)```", text, re.S)
    html = m.group(1) if m else (text if "<html" in text.lower() else None)
    d = HERE / "pages" / f"{b['id']}--{tag}"
    d.mkdir(parents=True, exist_ok=True)
    (d / "data.json").write_text(json.dumps(b["data"], ensure_ascii=False), encoding="utf-8")
    if html:
        (d / "index.html").write_text(html, encoding="utf-8"); out["bytes"] = len(html.encode())
    else:
        (d / "raw.txt").write_text(text, encoding="utf-8"); out["no_html"] = True
    print(json.dumps(out, ensure_ascii=False), flush=True)
    return out

with ThreadPoolExecutor(5) as ex:
    res = list(ex.map(run, briefs))
(HERE / f"gen-{tag}.json").write_text(json.dumps(res, ensure_ascii=False, indent=1), encoding="utf-8")
