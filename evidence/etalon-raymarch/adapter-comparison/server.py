"""Loopback-only static server for a WebGPU A/B benchmark."""
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit
import sys

HERE=Path(__file__).resolve().parent
SITE=Path(sys.argv[1]).resolve()
SHADERS=(SITE.parent/'etalon'/'crates/etalon-render/src/shaders').resolve()
ETALON_FILES={'holographic_standalone.wgsl','holographic.wgsl','spectral.wgsl'}
class Benchmark(SimpleHTTPRequestHandler):
    def translate_path(self, path):
        route=unquote(urlsplit(path).path)
        if route.startswith('/shaders/'):
            relative=route.removeprefix('/shaders/')
            return str(SHADERS/relative if relative in ETALON_FILES else HERE/'__refused__')
        base=SITE if route.startswith(('/production/holographic-v2/', '/evidence/analytic-holo/')) else HERE
        file=(base/(route.lstrip('/') or 'index.html')).resolve()
        return str(file if file.is_relative_to(base) else base/'__refused__')
    def end_headers(self):
        self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
        self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
        super().end_headers()

ThreadingHTTPServer(('127.0.0.1',int(sys.argv[2])),Benchmark).serve_forever()


