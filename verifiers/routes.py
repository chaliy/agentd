"""Refresh the public session subroutes consumed by gateway_v1 tests."""
import json
import sys
from pathlib import Path

spec = json.loads(Path(sys.argv[1]).read_text())
routes = {
    path: {verb: {} for verb in item if verb in {"get", "post", "put", "patch", "delete"}}
    for path, item in spec["paths"].items()
    if path.startswith("/v1/platform/sessions/{session_id}/")
}
if not routes:
    raise SystemExit("No session subroutes found")
target = Path(__file__).resolve().parents[1] / "tests/fixtures/session-routes.json"
target.write_text(json.dumps({"paths": routes}, indent=2, sort_keys=True) + "\n")
