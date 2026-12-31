# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Local review host: fixed bounded demos, true seek-based HTTP 206 Range streaming,
COEP/CORP federation headers, and deterministic local mirror failover / tamper endpoints."""
import argparse, json, hashlib, os, time, threading, sys, urllib.request, urllib.error
from pathlib import Path
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from urllib.parse import urlsplit, unquote, parse_qs

sys.path.insert(0, str(Path(__file__).resolve().parent))
from http_range import satisfiable_range
from synth_bridge import SynthBridge

ROOT = Path(__file__).resolve().parents[1]


def _first_existing(env_name, candidates):
    val = os.environ.get(env_name, "").strip()
    if val:
        return Path(val).resolve()
    for cand in candidates:
        if cand.exists():
            return cand.resolve()
    return candidates[0].resolve()


DOCS = _first_existing(
    "QUALIADB_DOCS_ROOT",
    [ROOT.parent / "qualiaDB" / "docs", ROOT.parent.parent / "mediaprophet" / "qualiaDB" / "docs"],
)
INTENTECO_ROOT = _first_existing(
    "INTENTECO_ROOT",
    [
        ROOT.parent / "eco-intent",
        ROOT.parent / "intenteco",
        ROOT.parent.parent / "intenteco",
        ROOT.parent.parent / "eco-intent",
    ],
)
POIESIS_ROOT = _first_existing(
    "POIESIS_ROOT",
    [
        ROOT.parent / "poiesis",
        ROOT.parent / "qualia-poiesis",
        ROOT.parent.parent / "qualia-poiesis",
        ROOT.parent.parent / "poiesis",
    ],
)
HUMANCENTRICHEALTH_ROOT = _first_existing(
    "HUMANCENTRICHEALTH_ROOT",
    [
        ROOT.parent / "humancentrichealth",
        ROOT.parent.parent / "humancentrichealth",
    ],
)
SIBLING_CACHE_ROOT = Path(
    os.environ.get("WEBIZEN_SIBLING_CACHE_DIR", str(Path.home() / ".cache" / "webizen-sibling-repos"))
).resolve()
_MISSING_REMOTE_CACHE = set()
_CACHE_LOCK = threading.Lock()
EXCLUDED_POIESIS_SLUGS = frozenset({"website"})


def _fetch_sibling_remote_to_cache(gh_org, slug, sub):
    cache_base = (SIBLING_CACHE_ROOT / gh_org / slug).resolve()
    dest = (cache_base / sub).resolve()
    if not dest.is_relative_to(cache_base):
        return None
    if dest.is_file():
        return dest
    if os.environ.get("WEBIZEN_OFFLINE_ONLY") == "1":
        return None
    key = (gh_org, slug, sub)
    with _CACHE_LOCK:
        if key in _MISSING_REMOTE_CACHE:
            return None
        if dest.is_file():
            return dest
        url = f"https://raw.githubusercontent.com/{gh_org}/{slug}/main/{sub}"
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "webizen-world-server/0.0.41.7"})
            with urllib.request.urlopen(req, timeout=20) as resp:
                if resp.status != 200:
                    _MISSING_REMOTE_CACHE.add(key)
                    return None
                data = resp.read(64 * 1024 * 1024 + 1)
            if len(data) > 64 * 1024 * 1024:
                _MISSING_REMOTE_CACHE.add(key)
                return None
            dest.parent.mkdir(parents=True, exist_ok=True)
            tmp = dest.with_name(f".{dest.name}.{os.getpid()}.{threading.get_ident()}.tmp")
            tmp.write_bytes(data)
            os.replace(tmp, dest)
            return dest
        except (urllib.error.HTTPError, urllib.error.URLError, OSError, TimeoutError):
            _MISSING_REMOTE_CACHE.add(key)
            return None


def _resolve_sibling_repo(raw_path):
    """Resolve read-only /intenteco/<slug>/<subpath> or /poiesis/<slug>/<subpath> to local repo or cache."""
    if "\\" in raw_path:
        return None
    unq = unquote(raw_path)
    if "\\" in unq:
        return None
    if unq.startswith("/intenteco/"):
        mount_root = INTENTECO_ROOT
        rest = unq[11:]
        excluded = frozenset()
        gh_org = "intenteco"
    elif unq.startswith("/poiesis/"):
        mount_root = POIESIS_ROOT
        rest = unq[9:]
        excluded = EXCLUDED_POIESIS_SLUGS
        gh_org = "qualia-poiesis"
    elif unq.startswith("/humancentrichealth/"):
        mount_root = HUMANCENTRICHEALTH_ROOT
        rest = unq[20:]
        excluded = frozenset()
        gh_org = "humancentrichealth"
    else:
        return None
    slug, sep, sub = rest.partition("/")
    if not sep or not sub or not slug or slug.startswith(".") or slug in excluded:
        return None
    if not all(c.isalnum() or c in "-_" for c in slug):
        return None
    parts = sub.split("/")
    if any(p in ("", ".", "..") or p.startswith(".git") for p in parts):
        return None
    base = (mount_root / slug).resolve()
    if base.is_dir():
        dest = (base / sub).resolve()
        if dest.is_relative_to(base) and dest.is_file():
            return dest
    return _fetch_sibling_remote_to_cache(gh_org, slug, sub)


def _strip_mirror_prefix(clean_path):
    """Return (mirror_mode, inner_path) for /mirror/* and /assets.webizen.au/* aliases."""
    if clean_path.startswith("/mirror/primary-offline/"):
        return ("primary-offline", "/" + clean_path[len("/mirror/primary-offline/") :])
    if clean_path.startswith("/mirror/primary/"):
        return ("primary", "/" + clean_path[len("/mirror/primary/") :])
    if clean_path.startswith("/mirror/secondary/"):
        return ("secondary", "/" + clean_path[len("/mirror/secondary/") :])
    if clean_path.startswith("/mirror/tampered/"):
        return ("tampered", "/" + clean_path[len("/mirror/tampered/") :])
    if clean_path.startswith("/assets.webizen.au/"):
        return ("federated-local", "/" + clean_path[len("/assets.webizen.au/") :])
    return (None, clean_path)


sys.path.insert(0, str(ROOT / "adapters/qualiadb"))
from graph_paths import GraphPaths

public_graph = GraphPaths(ROOT / "publication/generated")
bridge = None
_bridge_lock = threading.Lock()
busy = threading.Semaphore(1)


def _get_bridge():
    global bridge
    if bridge is None:
        with _bridge_lock:
            if bridge is None:
                bridge = SynthBridge(ROOT)
    return bridge


def literal(value):
    if isinstance(value, dict):
        return "{" + ",".join(k + ":" + literal(v) for k, v in value.items()) + "}"
    if isinstance(value, list):
        return "[" + ",".join(literal(v) for v in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def recipe(kind, value):
    header = 'requires [capability("capability.invoke")];\n'
    if kind == "terrain":
        args = {
            "tile_resolution": 64,
            "cell_spacing_m": 1,
            "base_height_m": 0,
            "width": 512,
            "height": 512,
            "strokes": [
                {"op": "raise", "x": 30, "y": 32, "radius": 25, "strength": value, "falloff": "gaussian"},
                {"op": "raise", "x": 46, "y": 44, "radius": 18, "strength": value * 0.7},
                {"op": "lower", "x": 18, "y": 24, "radius": 9, "strength": 4},
            ],
        }
        return (
            header
            + f'let volume=capability.invoke("hypermedia.geodesy.sculpt_terrain",{literal(args)});\n'
            + 'let png=capability.invoke("hypermedia.radiance.encode_rgba_png",{image:volume.relief_rgba});\n'
            + 'let matter=capability.invoke("hypermedia.geodesy.compile_m64",{heightfield:volume.heightfield});\n'
            + 'let mut asset={files:[{key:"terrain.png",resource:png},{key:"terrain.m64",resource:matter}]};'
        )
    if kind == "light":
        args = {
            "origin": [-2, -2, -2],
            "voxel_size": 0.5,
            "grid_dims": [1, 1, 1],
            "sources": [{"position": [0, 0, 0], "e_amplitude": [value, value / 3, value / 6], "wavelength_nm": 550}],
        }
        return (
            header
            + f'let volume=capability.invoke("hypermedia.electromagnetics.compile_emf",{literal(args)});\n'
            + 'let image=capability.invoke("hypermedia.electromagnetics.render_spectral_slice",{emf:volume,axis:"z",slice_index:4,width:512,height:512,exposure:0.15});\n'
            + 'let png=capability.invoke("hypermedia.radiance.encode_rgba_png",{image:image});\n'
            + 'let mut asset={files:[{key:"field.emf",resource:volume},{key:"spectrum.png",resource:png}]};'
        )
    if kind == "sound":
        return (
            header
            + f'let tone=capability.invoke("hypermedia.acoustics.synthesize_tone",{{frequency:{value},sample_rate:24000,frames:24000,amplitude:0.15}});\n'
            + 'let wav=capability.invoke("hypermedia.acoustics.encode_wav",{audio:tone});\n'
            + 'let mut asset={files:[{key:"tone.wav",resource:wav}]};'
        )
    raise ValueError("Unknown production recipe")


def _is_cors_asset_path(clean_path):
    return clean_path.startswith(
        ("/intenteco/", "/poiesis/", "/humancentrichealth/", "/data/ewm/", "/realms/", "/mirror/", "/assets.webizen.au/")
    ) or clean_path.endswith(".pmtiles")


class Handler(SimpleHTTPRequestHandler):
    def translate_path(self, path):
        raw = urlsplit(path).path
        unq = unquote(raw)
        _, inner = _strip_mirror_prefix(unq)
        if inner.startswith(("/intenteco/", "/poiesis/", "/humancentrichealth/")):
            dest = _resolve_sibling_repo(inner)
            return str(dest) if dest is not None else str(ROOT / "__refused__")
        rel = inner
        if rel.startswith("/source/"):
            base = DOCS
            rel = rel[8:]
        elif rel.startswith("/publication/"):
            base = ROOT / "publication/generated"
            rel = rel[13:]
            if rel == "world.q42" and (base / "current.json").is_file():
                rel = json.loads((base / "current.json").read_text(encoding="utf-8")).get("q42", "world.q42")
        elif rel.startswith(
            ("/data/", "/plans/", "/evidence/", "/artifacts/", "/recipes/", "/publication/", "/migration/", "/schemas/", "/packages/")
        ):
            base = ROOT
            rel = rel.lstrip("/")
        else:
            base = ROOT / "site"
            rel = rel.lstrip("/") or "index.html"
        dest = (base / rel).resolve()
        return str(dest if dest.is_relative_to(base.resolve()) else base / "__refused__")

    def end_headers(self):
        clean_path = unquote(urlsplit(self.path).path)
        is_cors_asset = _is_cors_asset_path(clean_path)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Cross-Origin-Resource-Policy", "cross-origin" if is_cors_asset else "same-origin")
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Accept-Ranges", "bytes")
        if is_cors_asset:
            self.send_header("Access-Control-Allow-Origin", "*")
            self.send_header(
                "Access-Control-Expose-Headers",
                "Content-Range, Content-Length, Accept-Ranges, ETag, X-Webizen-Mirror",
            )
        super().end_headers()

    def do_OPTIONS(self):
        if _is_cors_asset_path(unquote(urlsplit(self.path).path)):
            self.send_response(204)
            self.send_header("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS")
            self.send_header("Access-Control-Allow-Headers", "Range, If-None-Match")
            self.end_headers()
            return
        self.send_error(405)

    def json_response(self, data, status=200):
        raw = json.dumps(data, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def _check_mirror_outage(self):
        split = urlsplit(self.path)
        clean_path = unquote(split.path)
        mode, _ = _strip_mirror_prefix(clean_path)
        qs = parse_qs(split.query)
        fail_param = (qs.get("fail") or [""])[0]
        sim_hdr = self.headers.get("X-Simulate-Mirror-Outage", "")
        if mode == "primary-offline" or (mode == "primary" and (fail_param == "503" or sim_hdr == "1")):
            self.send_response(503)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("X-Webizen-Mirror", "primary-offline")
            self.end_headers()
            self.wfile.write(b"Primary mirror offline; fail over to secondary mirror")
            return mode, True
        return mode, False

    def do_HEAD(self):
        mode, halted = self._check_mirror_outage()
        if halted:
            return
        file_path = Path(self.translate_path(urlsplit(self.path).path))
        if not file_path.is_file():
            return self.send_error(404)
        total = file_path.stat().st_size
        self.send_response(200)
        self.send_header("Content-Type", self.guess_type(str(file_path)) or "application/octet-stream")
        self.send_header("Content-Length", str(total))
        if mode:
            self.send_header("X-Webizen-Mirror", mode)
        self.end_headers()

    def do_GET(self):
        split = urlsplit(self.path)
        if split.path == "/api/status":
            try:
                b = _get_bridge()
                return self.json_response(
                    {
                        "catalog_count": b.catalog.get("count"),
                        "binary": b.binary.name,
                        "execution": "local native MCP",
                        "arbitrary_source_api": False,
                    }
                )
            except Exception as e:
                return self.json_response({"error": str(e)}, 503)

        mode, halted = self._check_mirror_outage()
        if halted:
            return

        rng = self.headers.get("Range")
        if rng and rng.startswith("bytes="):
            file_path = Path(self.translate_path(split.path))
            try:
                total = file_path.stat().st_size
            except OSError:
                return self.send_error(404)
            window = satisfiable_range(rng, total)
            if window is None:
                self.send_response(416)
                self.send_header("Content-Range", f"bytes */{total}")
                self.end_headers()
                return
            start, end = window
            length = end - start + 1
            try:
                with file_path.open("rb") as fh:
                    fh.seek(start)
                    chunk = bytearray(fh.read(length))
            except OSError:
                return self.send_error(404)
            if mode == "tampered" and len(chunk) > 0:
                chunk[0] ^= 0x01
            self.send_response(206)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Range", f"bytes {start}-{end}/{total}")
            self.send_header("Content-Length", str(len(chunk)))
            if mode:
                self.send_header("X-Webizen-Mirror", f"{mode}-local")
            self.end_headers()
            self.wfile.write(bytes(chunk))
            return

        if mode == "tampered":
            file_path = Path(self.translate_path(split.path))
            try:
                data = bytearray(file_path.read_bytes())
            except OSError:
                return self.send_error(404)
            if len(data) > 0:
                data[0] ^= 0x01
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(len(data)))
            self.send_header("X-Webizen-Mirror", "tampered-local")
            self.end_headers()
            self.wfile.write(bytes(data))
            return

        super().do_GET()

    def do_POST(self):
        origin = self.headers.get("Origin")
        host = self.headers.get("Host")
        if origin and origin != "http://" + host:
            return self.json_response({"error": "Same-origin requests only"}, 403)
        if int(self.headers.get("Content-Length", "0")) > 4096:
            return self.json_response({"error": "Request too large"}, 413)
        if not busy.acquire(blocking=False):
            return self.json_response({"error": "A demonstration is already running. Try again after it finishes."}, 409)
        try:
            body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", "0"))))
            kind = body.get("kind")
            value = body.get("value")
            if self.path != "/api/demo":
                return self.json_response({"error": "Unknown endpoint"}, 404)
            if kind in ("terrain", "light", "sound"):
                lo, hi = {"terrain": (2, 30), "light": (1, 20), "sound": (110, 880)}[kind]
                if not isinstance(value, (int, float)) or not lo <= value <= hi:
                    raise ValueError("Parameter outside the supported range")
                source = recipe(kind, value)
                result = _get_bridge().produce(source, kind)
                result["source"] = source
                return self.json_response(result)
            if kind == "query":
                if value not in ("all", "information", "knowledge", "socioeconomic"):
                    raise ValueError("Unknown public relationship")
                result = public_graph.relationships(value)
                return self.json_response(
                    {
                        "query": "Native Q42 relationship selection: " + value,
                        "result": {"returned": len(result["rows"])},
                        "readable": result["rows"],
                        "receipt": result,
                        "execution": "Native QualiaDB Q42 reader",
                        "source_graph": result["graph_uri"],
                    }
                )
            if kind == "rights":
                if value not in ("community_summary", "individual_records"):
                    raise ValueError("Unknown synthetic request")
                norms = [
                    {"subject": 101, "predicate": 17, "object": 201, "context": 301, "metadata": 2000000000, "parity": 0},
                    {"subject": 101, "predicate": 18, "object": 202, "context": 301, "metadata": 2000000000, "parity": 0},
                ]
                result = _get_bridge().call("evaluate_modality", {"modality": "deontic", "now_unix": 1794787200, "quins": norms})
                index = 0 if value == "community_summary" else 1
                verdict = result["verdicts"][index]
                permitted = verdict.get("status") == "Active" and verdict.get("opcode") == 17
                return self.json_response(
                    {
                        "request": value,
                        "permitted": permitted,
                        "result": result,
                        "norms": norms,
                        "output": {"observation_count": 12, "dataset": "synthetic community observations"} if permitted else None,
                        "execution": "QualiaDB deontic evaluator via current Synth MCP; server applies selected active norm",
                        "scope": "Authored synthetic purpose-specific example, not general rights compliance or authentication",
                    }
                )
            if kind == "path":
                if value not in ("learn", "research", "create", "participate"):
                    raise ValueError("Unknown declared purpose")
                selected = public_graph.select(
                    value,
                    locale=body.get("locale", "en-AU"),
                    support_preferences=body.get("support_preferences", []),
                )
                payload = json.dumps(
                    {
                        "purpose": value,
                        "places": selected["places"],
                        "graph_sha256": selected["selection_receipt"]["graph_sha256"],
                    },
                    separators=(",", ":"),
                )
                source = 'let mut asset={files:[{key:"path.json",kind:"json",text:' + json.dumps(payload) + "}]};"
                selected["production"] = _get_bridge().produce(source, "path")
                return self.json_response(selected)
            raise ValueError("Unknown demonstration")
        except (ValueError, KeyError) as e:
            self.json_response({"error": str(e)}, 400)
        except Exception as e:
            self.json_response({"error": str(e)}, 503)
        finally:
            busy.release()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=8800)
    parser.add_argument(
        "--static-only",
        action="store_true",
        help="Serve static files and RFC 7233 HTTP 206 Range windows without booting Synth MCP eagerly",
    )
    args = parser.parse_args()
    b = None
    if not args.static_only:
        b = _get_bridge()
        print("Synth operations:", b.catalog.get("count"), flush=True)
        pointer = json.loads((ROOT / "publication/generated/current.json").read_text(encoding="utf-8"))
        name = pointer.get("q42")
        if (
            not isinstance(name, str)
            or not name
            or Path(name).name != name
            or name in (".", "..")
            or "/" in name
            or "\\" in name
        ):
            raise ValueError(f"Invalid q42 pointer in current.json: {name!r}")
        gen_root = (ROOT / "publication/generated").resolve()
        graph = (gen_root / name).resolve()
        if graph.is_relative_to(gen_root) and graph.exists():
            print("Graph:", b.call("ingest_ontology", {"path": str(graph), "context_hash": 75001}), flush=True)
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"World preview http://127.0.0.1:{args.port}/", flush=True)
    try:
        server.serve_forever()
    finally:
        if b is not None:
            b.close()
