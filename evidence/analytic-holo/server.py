import http.server, mimetypes, sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

HERE = Path(__file__).resolve().parent
SITE = Path(sys.argv[1]).resolve()

class Benchmark(http.server.SimpleHTTPRequestHandler):
    def translate_path(self, path):
        route = unquote(urlsplit(path).path)
        if route.startswith(('/pkg/', '/world/')):
            root, rel = SITE / 'site', route.lstrip('/')
        elif route.startswith('/production/holographic-v2/'):
            root, rel = SITE, route.lstrip('/')
        else:
            root, rel = HERE, route.lstrip('/') or 'benchmark.html'
        safe = (root / rel).resolve()
        return str(safe if safe.is_relative_to(root.resolve()) else root / '__refused__')
    def end_headers(self):
        self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
        self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
        self.send_header('Cross-Origin-Resource-Policy', 'same-origin')
        super().end_headers()
mimetypes.add_type('application/wasm', '.wasm')
http.server.ThreadingHTTPServer(('127.0.0.1', int(sys.argv[2])), Benchmark).serve_forever()


