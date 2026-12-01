#!/usr/bin/env python3
"""Static server for a production build with the headers the app wants (COOP/COEP) and the
right MIME type for .wasm. Usage: serve.py [dir] [port]   (default: web/dist, 8766)

Run it detached; it stops when the sandbox session is interrupted, so start it again before
every browser check:
  python3 -c "import subprocess,sys; subprocess.Popen([sys.executable,'tools/browser/serve.py'],
      stdout=open('/tmp/serve.log','w'), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
      start_new_session=True)"
"""
import functools
import http.server
import os
import socketserver
import sys

root = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "..", "web", "dist"))
port = int(sys.argv[2]) if len(sys.argv) > 2 else 8766


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript", ".mjs": "text/javascript"}

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


socketserver.TCPServer.allow_reuse_address = True
with socketserver.ThreadingTCPServer(("127.0.0.1", port), functools.partial(Handler, directory=root)) as server:
    server.serve_forever()
