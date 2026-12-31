#!/usr/bin/env python3
"""Aggregate Cargo JSON compiler diagnostics without printing source or messages."""
import collections
import json
from pathlib import Path
import re
import sys


def safe_path(raw):
    raw = re.sub(r"/+", "/", str(raw).replace("\\", "/"))
    # Never expose absolute build/runner or external dependency paths.
    for prefix in ("src-tauri/", "sync-server/"):
        if prefix in raw:
            raw = prefix + raw.rsplit(prefix, 1)[-1]
            break
    if re.fullmatch(r"(?:src/|src-tauri/|sync-server/|plugins/|tests/|build\.rs$)[a-zA-Z0-9_/.-]*", raw) and ".." not in raw.split("/"):
        return raw
    if raw == "build.rs":
        return raw
    return "<external-or-unattributed>"


def summarize(lines):
    occurrences = collections.Counter()
    unique_locations = collections.Counter()
    finish = None
    compiler_messages = 0
    no_span = 0
    bad_json = 0
    for line in lines:
        if not line.lstrip().startswith("{"):
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            bad_json += 1
            continue
        if obj.get("reason") == "build-finished":
            finish = obj.get("success")
        if obj.get("reason") != "compiler-message":
            continue
        msg = obj["message"]
        if msg.get("level") not in ("error", "warning"):
            continue
        compiler_messages += 1
        code = (msg.get("code") or {}).get("code") or "<uncoded>"
        if not re.fullmatch(r"[a-zA-Z0-9_:<>-]+", code):
            code = "<uncoded>"
        spans = [span for span in msg.get("spans", []) if span.get("is_primary")]
        if not spans:
            no_span += 1
            continue
        span = spans[0]
        path = safe_path(span.get("file_name", ""))
        occurrences[(code, path)] += 1
        line_no = span.get("line_start") or 0
        column = span.get("column_start") or 0
        unique_locations[(code, path, line_no, column)] += 1
    by_lint = collections.Counter()
    by_file = collections.Counter()
    for (code, path), count in occurrences.items():
        by_lint[code] += count
        by_file[path] += count
    return {
        "compiler_messages_total": compiler_messages,
        "primary_span_diagnostics": sum(occurrences.values()),
        "no_primary_span_diagnostics": no_span,
        "unique_lint_file_location": len(unique_locations),
        "malformed_json_lines": bad_json,
        "build_finished_success": finish,
        "by_lint": dict(sorted(by_lint.items())),
        "by_file": dict(sorted(by_file.items())),
        "locations": [
            {"lint": code, "file": path, "line": line, "column": column, "count": count}
            for (code, path, line, column), count in sorted(unique_locations.items())
        ],
        "by_lint_file": [
            {"lint": code, "file": path, "count": count}
            for (code, path), count in sorted(occurrences.items())
        ],
    }


def main():
    report = summarize(Path(sys.argv[1]).read_text(encoding="utf-8-sig").splitlines())
    Path(sys.argv[2]).write_text(json.dumps(report, ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
    # These fields contain only counts, validated lint codes and repository paths.
    print("Clippy aggregate:", json.dumps({k: v for k, v in report.items() if k != "locations"}, ensure_ascii=True, sort_keys=True))
    for location in report["locations"]:
        print("Clippy location:", json.dumps(location, ensure_ascii=True, sort_keys=True))
    if report["malformed_json_lines"] or report["build_finished_success"] is None:
        raise SystemExit("Cargo JSON diagnostic stream incomplete")


if __name__ == "__main__":
    main()
