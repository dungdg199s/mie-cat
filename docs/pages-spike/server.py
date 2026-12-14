"""Spike server: serves pages like the app would (CSP per page, SDK, UI kit, libs) plus a test harness."""
import json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse, unquote

HERE = Path(__file__).resolve().parent
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8810
ORIGIN = f"http://127.0.0.1:{PORT}"
MIME = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8",
        ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png"}

def csp(pid):
    own = f"{ORIGIN}/pages/{pid}/"
    return (f"default-src 'none'; script-src {ORIGIN}/__page-sdk.js {ORIGIN}/__lib/ {own} 'unsafe-inline'; "
            f"style-src {ORIGIN}/__ui.css {ORIGIN}/__lib/ {own} 'unsafe-inline'; img-src {own} data: blob:; "
            f"font-src {own}; connect-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'")

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def send(self, code, body, mime, extra=None):
        self.send_response(code); self.send_header("Content-Type", mime); self.send_header("Cache-Control", "no-store")
        self.send_header("Access-Control-Allow-Origin", "*")
        for k, v in (extra or {}).items(): self.send_header(k, v)
        self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        p = unquote(urlparse(self.path).path)
        fixed = {"/__page-sdk.js": "page-sdk.js", "/__ui.css": "ui.css", "/harness.html": "harness.html"}
        if p in fixed:
            f = HERE / fixed[p]; return self.send(200, f.read_bytes(), MIME[f.suffix])
        if p == "/api/pages":
            ids = sorted(d.name for d in (HERE / "pages").iterdir() if (d / "index.html").is_file())
            return self.send(200, json.dumps(ids).encode(), MIME[".json"])
        for prefix, root in (("/__lib/", HERE / "lib"), ("/pages/", HERE / "pages")):
            if p.startswith(prefix):
                f = (root / p[len(prefix):]).resolve()
                if root.resolve() in f.parents and f.is_file():
                    extra = {"Content-Security-Policy": csp(p.split("/")[2])} if prefix == "/pages/" and f.suffix == ".html" and "nocsp" not in self.path else None
                    return self.send(200, f.read_bytes(), MIME.get(f.suffix, "application/octet-stream"), extra)
        self.send(404, b"not found", "text/plain")
    def do_POST(self):
        if urlparse(self.path).path == "/api/results":
            (HERE / "results.json").write_bytes(self.rfile.read(int(self.headers["Content-Length"])))
            return self.send(200, b"{}", MIME[".json"])
        self.send(404, b"", "text/plain")

print(f"spike: {ORIGIN}/harness.html", flush=True)
ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
