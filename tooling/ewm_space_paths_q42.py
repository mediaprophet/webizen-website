"""Seal SPACE-09 charted-path.n3 to Q42VOL v4 space-paths.q42.

N3 is the producer RDF. Changing the N3 and re-running this sealer changes
the path facts without a host rebuild. Visitors never read N3. q42_web.exe
writes SuperBlocks of NQuins. Host QuinIndex reads rel: copies of ocs: facts.

Does not write camp-sequence.n3, macros.rs, JSON/JS under data/ewm/space-camp,
or first-paint.json. streaming.default stays false. inner_ranges stays false.
"""
from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HELPER = ROOT / "adapters/qualiadb/q42_web.exe"
N3_PATH = ROOT / "data/ewm/space-camp/charted-path.n3"
Q42_PATH = ROOT / "data/ewm/space-camp/space-paths.q42"
FIRST_PAINT = ROOT / "data/ewm/first-paint.json"
CAMP_N3 = ROOT / "data/ewm/camp-sequence.n3"
CAMP_PY = ROOT / "tooling/ewm_camp_q42.py"

BASE = "https://webizen.au/"
REL = BASE + "relation/"
OCS = BASE + "ontology/ocs#"
RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"
RDFS = "http://www.w3.org/2000/01/rdf-schema#"
XSD = "http://www.w3.org/2001/XMLSchema#"
PATH_NS = BASE + "space-camp/path/"
INDEX_IRI = BASE + "space-camp/space-paths"
SCHEMA = "webizen.charted-path/v1"
PLAYABLE = "did:q42:design:ocs_star_taxi"
REQUIRED_PATHS = ("camp-to-moon", "camp-to-sun", "camp-to-starman")
VOLUME_CAP = 16 * 1024 * 1024
NUMBER = re.compile(r"^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?$")
TRADEMARK = re.compile(r"tesla|spacex|elon", re.IGNORECASE)
FORBIDDEN_TOKENS = (
    "Timeline.json",
    "INFERRED_WORK",
    "Tesla",
    "SpaceX",
    "Elon",
    "tesla",
    "spacex",
    "elon",
)
OCS_TO_REL = {
    "hasPath": "hasPath",
    "hasWaypoint": "hasWaypoint",
    "waypoint": "hasWaypoint",
    "copilotLine": "copilotLine",
    "seq": "seq",
    "usri": "usri",
    "scaleRegime": "scaleRegime",
    "altitudeM": "altitudeM",
    "frame": "frame",
    "frameId": "frameId",
    "cardToken": "cardToken",
    "enuX": "enuX",
    "enuY": "enuY",
    "enuZ": "enuZ",
    "playableCraft": "playableCraft",
    "pathId": "id",
    "id": "id",
    "schema": "schema",
    "volumeUrl": "volumeUrl",
    "freeFlyRemainsAvailable": "freeFlyRemainsAvailable",
    "notLock": "notLock",
    "index": "index",
    "label": "label",
    "kind": "kind",
    "notTheExhibit": "notTheExhibit",
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def refuse_forbidden(text: str, label: str) -> None:
    for token in FORBIDDEN_TOKENS:
        if token in text:
            raise SystemExit(f"{label} contains forbidden token {token}")
    if TRADEMARK.search(text):
        raise SystemExit(f"{label} contains a trademark token")


def refuse_json_js(folder: Path) -> None:
    if not folder.is_dir():
        return
    for path in folder.rglob("*"):
        if not path.is_file():
            continue
        if path.suffix.lower() in {".json", ".js", ".mjs"}:
            raise SystemExit(f"SPACE-09 must not mint JSON/JS visitor files: {path}")


def tokenize(src: str) -> list[str]:
    tokens: list[str] = []
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch in " \t\r\n":
            i += 1
            continue
        if ch == "#":
            while i < n and src[i] not in "\n\r":
                i += 1
            continue
        if src.startswith("@prefix", i) or src.startswith("@PREFIX", i):
            tokens.append("@prefix")
            i += 7
            continue
        if ch == "<":
            j = src.find(">", i)
            if j < 0:
                raise SystemExit("Unclosed IRI in charted-path.n3")
            tokens.append(src[i : j + 1])
            i = j + 1
            continue
        if ch == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\" and j + 1 < n:
                    j += 2
                    continue
                if src[j] == '"':
                    break
                j += 1
            if j >= n:
                raise SystemExit("Unclosed string in charted-path.n3")
            lit = src[i : j + 1]
            j += 1
            if j + 1 < n and src[j : j + 2] == "^^":
                j += 2
                if j < n and src[j] == "<":
                    k = src.find(">", j)
                    if k < 0:
                        raise SystemExit("Unclosed datatype IRI in charted-path.n3")
                    lit += src[j - 2 : k + 1]
                    j = k + 1
                else:
                    k = j
                    while k < n and (src[k].isalnum() or src[k] in ":_-"):
                        k += 1
                    lit += "^^" + src[j:k]
                    j = k
            tokens.append(lit)
            i = j
            continue
        if ch.isdigit() or (ch == "-" and i + 1 < n and src[i + 1].isdigit()):
            j = i + 1 if ch == "-" else i
            while j < n and src[j].isdigit():
                j += 1
            if j < n and src[j] == "." and j + 1 < n and src[j + 1].isdigit():
                j += 1
                while j < n and src[j].isdigit():
                    j += 1
            if j < n and src[j] in "eE":
                k = j + 1
                if k < n and src[k] in "+-":
                    k += 1
                if k < n and src[k].isdigit():
                    j = k
                    while j < n and src[j].isdigit():
                        j += 1
            tokens.append(src[i:j])
            i = j
            continue
        if ch in ".;,":
            tokens.append(ch)
            i += 1
            continue
        j = i
        while j < n and not src[j].isspace() and src[j] not in ".;,#<>\"":
            j += 1
        word = src[i:j]
        if not word:
            raise SystemExit(f"Unexpected character in charted-path.n3 at {i}")
        tokens.append(word)
        i = j
    return tokens


def expand(term: str, prefixes: dict[str, str]) -> str:
    if term == "a":
        return RDF + "type"
    if term.startswith("<") and term.endswith(">"):
        return term[1:-1]
    if term.startswith('"'):
        body, dtype = split_literal(term)
        if dtype in {XSD + "double", XSD + "float", XSD + "decimal", XSD + "integer", XSD + "int"}:
            return body
        if dtype in {XSD + "boolean"}:
            return body
        return body
    if term in ("true", "false") or NUMBER.match(term):
        return term
    if ":" in term:
        prefix, local = term.split(":", 1)
        base = prefixes.get(prefix)
        if base is None:
            raise SystemExit(f"Unknown prefix {prefix}: in charted-path.n3")
        return base + local
    raise SystemExit(f"Cannot expand N3 term {term}")


def split_literal(token: str) -> tuple[str, str | None]:
    if "^^" in token:
        raw, dtype = token.rsplit("^^", 1)
        body = json.loads(raw)
        if dtype.startswith("<") and dtype.endswith(">"):
            return body, dtype[1:-1]
        if ":" in dtype:
            return body, dtype
        return body, dtype
    return json.loads(token), None


def parse_n3(text: str) -> list[list[str]]:
    tokens = tokenize(text)
    prefixes: dict[str, str] = {
        "rdf": RDF,
        "rdfs": RDFS,
        "xsd": XSD,
        "ocs": OCS,
        "rel": REL,
        "path": PATH_NS,
    }
    triples: list[list[str]] = []
    i = 0

    def peek() -> str | None:
        return tokens[i] if i < len(tokens) else None

    def take() -> str:
        nonlocal i
        if i >= len(tokens):
            raise SystemExit("Unexpected end of charted-path.n3")
        tok = tokens[i]
        i += 1
        return tok

    while peek() is not None:
        if peek() == "@prefix":
            take()
            name = take()
            iri = take()
            if not name.endswith(":"):
                raise SystemExit("@prefix name must end with :")
            if not (iri.startswith("<") and iri.endswith(">")):
                raise SystemExit("@prefix value must be an IRI")
            if take() != ".":
                raise SystemExit("@prefix must end with .")
            prefixes[name[:-1]] = iri[1:-1]
            continue
        subject = expand(take(), prefixes)
        while True:
            pred_tok = take()
            pred = expand(pred_tok, prefixes)
            while True:
                obj = expand(take(), prefixes)
                triples.append([subject, pred, obj])
                nxt = peek()
                if nxt == ",":
                    take()
                    continue
                break
            nxt = peek()
            if nxt == ";":
                take()
                if peek() == ".":
                    take()
                    break
                continue
            if nxt == ".":
                take()
                break
            raise SystemExit("Expected ; or . in charted-path.n3")
    return triples


def host_object(predicate: str, obj: str) -> str:
    if predicate in {OCS + "frame", REL + "frame"} and obj.startswith("did:"):
        return obj
    if predicate in {OCS + "playableCraft", REL + "playableCraft"} and obj.startswith("did:"):
        return obj
    return obj


def emit_host_triples(raw: list[list[str]]) -> list[list[str]]:
    out: list[list[str]] = []
    seen: set[tuple[str, str, str]] = set()

    def add(s: str, p: str, o: str) -> None:
        row = (s, p, o)
        if row in seen:
            return
        seen.add(row)
        out.append([s, p, o])

    for s, p, o in raw:
        o = host_object(p, o)
        add(s, p, o)
        local = None
        if p.startswith(OCS):
            local = p[len(OCS) :]
        elif p.startswith(REL):
            local = p[len(REL) :]
        elif p == RDF + "type":
            add(s, REL + "kind", o)
            continue
        elif p == RDFS + "label":
            add(s, REL + "label", o)
            continue
        if local and local in OCS_TO_REL:
            rel_p = REL + OCS_TO_REL[local]
            add(s, rel_p, o)
            if local == "seq":
                add(s, REL + "index", o)
        if p == REL + "seq":
            add(s, REL + "index", o)
    return sorted(out)


def local_id(iri: str) -> str:
    for sep in ("/", ":", "#"):
        if sep in iri:
            iri = iri.rsplit(sep, 1)[-1]
    return iri


def facts_for(triples: list[list[str]], s: str, p: str) -> list[str]:
    return [o for sub, pred, o in triples if sub == s and pred == p]


def one(triples: list[list[str]], s: str, p: str) -> str:
    found = facts_for(triples, s, p)
    if len(found) != 1:
        raise SystemExit(f"Missing or ambiguous {p} on {s}")
    return found[0]


def as_float(term: str) -> float:
    n = float(term)
    if n != n or n in (float("inf"), float("-inf")):
        raise SystemExit(f"Non-finite number {term}")
    return n


def validate(triples: list[list[str]]) -> dict:
    kinds = facts_for(triples, INDEX_IRI, REL + "kind")
    if OCS + "ChartedPathIndex" not in kinds:
        raise SystemExit("space-paths index missing ChartedPathIndex")
    schema = one(triples, INDEX_IRI, REL + "schema")
    if schema != SCHEMA:
        raise SystemExit(f"space-paths schema must be {SCHEMA}")
    craft = one(triples, INDEX_IRI, REL + "playableCraft")
    if craft != PLAYABLE:
        raise SystemExit("playableCraft must remain did:q42:design:ocs_star_taxi")
    if one(triples, INDEX_IRI, REL + "freeFlyRemainsAvailable") != "true":
        raise SystemExit("freeFlyRemainsAvailable must be true")
    path_iris = facts_for(triples, INDEX_IRI, REL + "hasPath")
    ids = {local_id(iri): iri for iri in path_iris}
    for required in REQUIRED_PATHS:
        if required not in ids:
            raise SystemExit(f"Missing charted path {required}")
    summary = []
    for pid in REQUIRED_PATHS:
        iri = ids[pid]
        if OCS + "ChartedPath" not in facts_for(triples, iri, REL + "kind"):
            raise SystemExit(f"{pid} is not a ChartedPath")
        copilot = one(triples, iri, REL + "copilotLine")
        if not copilot.isascii():
            raise SystemExit(f"{pid} copilotLine must be ASCII")
        wps = facts_for(triples, iri, REL + "hasWaypoint")
        if len(wps) < 3:
            raise SystemExit(f"{pid} needs camp, LEO, and destination waypoints")
        ordered = sorted(
            wps,
            key=lambda w: as_float(one(triples, w, REL + "seq")),
        )
        regimes = [one(triples, w, REL + "scaleRegime") for w in ordered]
        if regimes[0] != "LocalEnu":
            raise SystemExit(f"{pid} first waypoint must be LocalEnu")
        if regimes[1] != "PlanetaryWgs84":
            raise SystemExit(f"{pid} second waypoint must be PlanetaryWgs84")
        if regimes[-1] != "HeliocentricIcrf":
            raise SystemExit(f"{pid} destination must be HeliocentricIcrf")
        leo_alt = as_float(one(triples, ordered[1], REL + "altitudeM"))
        if abs(leo_alt - 400000.0) > 1.0:
            raise SystemExit(f"{pid} LEO altitude must be 400 km")
        cards = [one(triples, w, REL + "cardToken") for w in ordered]
        if not all(tok.isascii() for tok in cards):
            raise SystemExit(f"{pid} card tokens must be ASCII")
        summary.append(
            {
                "id": pid,
                "label": one(triples, iri, REL + "label"),
                "copilotLine": copilot,
                "card": " -> ".join(cards),
                "waypoints": [local_id(w) for w in ordered],
                "usris": [one(triples, w, REL + "usri") for w in ordered],
            }
        )
    return {"paths": summary, "path_ids": list(REQUIRED_PATHS)}


def compile_volume(triples: list[list[str]]) -> dict:
    if not HELPER.is_file():
        raise SystemExit(f"Missing Q42 helper {HELPER}")
    Q42_PATH.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="space09-q42-") as tmp:
        tmp_dir = Path(tmp)
        triple_path = tmp_dir / "space-paths-triples.json"
        named = tmp_dir / "space-paths.q42"
        triple_path.write_text(
            json.dumps(triples, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        run = subprocess.run(
            [str(HELPER), "build", str(triple_path), str(named)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        if run.returncode:
            raise SystemExit(run.stderr.strip() or run.stdout.strip() or "q42_web build failed")
        raw = named.read_bytes()
        if raw[:3] != b"Q42":
            raise SystemExit("space-paths.q42 is not a Q42 volume")
        if len(raw) > VOLUME_CAP:
            raise SystemExit("space-paths.q42 exceeds 16 MiB whole-volume cap")
        Q42_PATH.write_bytes(raw)
        inspect = subprocess.run(
            [str(HELPER), "inspect", str(Q42_PATH)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=90,
        )
        if inspect.returncode:
            raise SystemExit(
                inspect.stderr.strip() or inspect.stdout.strip() or "q42_web inspect failed"
            )
        loaded = json.loads(inspect.stdout)
        if loaded.get("version") != 4:
            raise SystemExit("space-paths.q42 is not Q42VOL v4")
        if loaded.get("total_quins") != len(triples):
            raise SystemExit("space-paths quin count differs from authored triples")
        return loaded


def main() -> int:
    if not N3_PATH.is_file():
        raise SystemExit(f"Missing {N3_PATH}")
    paint_digest = sha256(FIRST_PAINT) if FIRST_PAINT.is_file() else None
    camp_digest = sha256(CAMP_N3) if CAMP_N3.is_file() else None
    camp_py_digest = sha256(CAMP_PY) if CAMP_PY.is_file() else None

    text = N3_PATH.read_text(encoding="utf-8")
    refuse_forbidden(text, "charted-path.n3")
    parsed = parse_n3(text)
    triples = emit_host_triples(parsed)
    refuse_forbidden(json.dumps(triples), "space-paths triples")
    report = validate(triples)
    loaded = compile_volume(triples)
    refuse_forbidden(Q42_PATH.read_bytes().decode("latin-1", errors="ignore"), "space-paths.q42")
    refuse_json_js(N3_PATH.parent)

    if paint_digest and sha256(FIRST_PAINT) != paint_digest:
        raise SystemExit("SPACE-09 must not rewrite data/ewm/first-paint.json")
    if camp_digest and sha256(CAMP_N3) != camp_digest:
        raise SystemExit("SPACE-09 must not rewrite camp-sequence.n3")
    if camp_py_digest and sha256(CAMP_PY) != camp_py_digest:
        raise SystemExit("SPACE-09 must not rewrite ewm_camp_q42.py")
    if FIRST_PAINT.is_file():
        catalog = json.loads(FIRST_PAINT.read_text(encoding="utf-8"))
        if len(catalog.get("first_paint") or []) != 24:
            raise SystemExit("Four-tuple first-paint must stay 24")
        if catalog.get("streaming", {}).get("default") is True:
            raise SystemExit("Producer refused streaming.default true")

    print(
        json.dumps(
            {
                "n3": str(N3_PATH.relative_to(ROOT)).replace("\\", "/"),
                "q42": str(Q42_PATH.relative_to(ROOT)).replace("\\", "/"),
                "q42_sha256": sha256(Q42_PATH),
                "q42_bytes": Q42_PATH.stat().st_size,
                "quins": loaded["total_quins"],
                "triples": len(triples),
                "schema": SCHEMA,
                "path_ids": report["path_ids"],
                "paths": report["paths"],
                "playable_craft": PLAYABLE,
                "encoding": "q42vol-v4-cbor-ld",
                "streaming_default": False,
                "inner_ranges": False,
                "free_fly": True,
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
