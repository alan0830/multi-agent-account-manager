"""One synthetic note fixture for the stable 1.1.0 -> 1.1.1 smoke.
Never prints database content or credentials. Not a complete upgrade test.
"""
import json
import os
import sqlite3
import sys
from pathlib import Path

if os.name != 'nt' or os.environ.get('GITHUB_ACTIONS') != 'true' or os.environ.get('RUNNER_ENVIRONMENT') != 'github-hosted' or os.environ.get('GITHUB_REPOSITORY') != 'alan0830/multi-agent-account-manager':
    raise SystemExit('fixture is restricted to the disposable fork Windows CI runner')

OP, DB = sys.argv[1:]
FIXTURE = {
    "id": "synthetic-ci-upgrade-note",
    "title": "CI fixture only",
    "content": "Synthetic data to verify note retention",
    "tags": ["ci"],
    "pinned": True,
    "createdAtMs": 123,
    "updatedAtMs": 123,
}
if OP not in {"seed", "verify"}:
    raise SystemExit("invalid smoke fixture operation")
path = Path(DB).resolve()
if not path.is_file() or path.name != "accounts.db":
    raise SystemExit("expected existing accounts.db from disposable runner")
# Do not create an empty database if the app failed to initialize.
with sqlite3.connect(path.as_uri() + ("?mode=rw" if OP == "seed" else "?mode=ro"), uri=True) as db:
    if db.execute("PRAGMA user_version").fetchone() != (2,):
        raise SystemExit("expected stable 1.1.x schema 2")
    if db.execute("PRAGMA quick_check").fetchone() != ("ok",):
        raise SystemExit("database integrity check failed")
    if OP == "seed":
        if db.execute("SELECT COUNT(*) FROM notes").fetchone() != (0,):
            raise SystemExit("expected a fresh synthetic profile")
        db.execute("INSERT INTO notes(owner,id,position,payload) VALUES(?,?,?,?)",
                   ("", FIXTURE["id"], 0, json.dumps(FIXTURE, separators=(",", ":"))))
    else:
        row = db.execute("SELECT payload FROM notes WHERE owner=? AND id=?",
                         ("", FIXTURE["id"])).fetchone()
        if row is None or json.loads(row[0]) != FIXTURE:
            raise SystemExit("synthetic note failed to survive upgrade")
print("synthetic note fixture " + OP + ": OK")
