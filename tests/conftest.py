# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
"""Root pytest configuration enforcing quarantine exclusion (ENF-01)."""
from __future__ import annotations

collect_ignore_glob = ["quarantine-retired-greps/*", "quarantine-retired-greps/**/*"]
