# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Strict RFC 7233 single-range HTTP byte parser matching worker/src/index.mjs."""

import re

_DIGITS_ONLY_RE = re.compile(r"[0-9]+")


def is_valid_range_syntax(range_header):
    """Validate a single RFC 7233 ``Range: bytes=...`` header without resource length.

    Accepts only ``bytes=<start>-<end>``, ``bytes=<start>-``, or ``bytes=-<suffix>``
    with ASCII decimal digits. Rejects malformed tokens, multi-ranges, reversed
    bounds, and zero-length suffix ranges fail-closed.
    """
    if not isinstance(range_header, str):
        return False
    trimmed = range_header.strip()
    if not trimmed.startswith("bytes="):
        return False
    spec = trimmed[6:].strip()
    if not spec or "," in spec:
        return False
    dash = spec.find("-")
    if dash < 0:
        return False
    left = spec[:dash].strip()
    right = spec[dash + 1 :].strip()
    if not left and not right:
        return False
    if not left:
        if _DIGITS_ONLY_RE.fullmatch(right) is None:
            return False
        return int(right, 10) > 0
    if _DIGITS_ONLY_RE.fullmatch(left) is None:
        return False
    if not right:
        return True
    if _DIGITS_ONLY_RE.fullmatch(right) is None:
        return False
    return int(right, 10) >= int(left, 10)


def satisfiable_range(range_header, size):
    """Return ``(start, end_inclusive)`` or ``None`` when unsatisfiable or malformed."""
    if not is_valid_range_syntax(range_header):
        return None
    if not isinstance(size, int) or isinstance(size, bool) or size <= 0:
        return None
    spec = range_header.strip()[6:].strip()
    dash = spec.find("-")
    left = spec[:dash].strip()
    right = spec[dash + 1 :].strip()

    if not left:
        suffix_len = int(right, 10)
        start = max(0, size - suffix_len)
        end = size - 1
    else:
        start = int(left, 10)
        if start >= size:
            return None
        if not right:
            end = size - 1
        else:
            end = min(int(right, 10), size - 1)
    return start, end
