"""The schemas test_chart.py checks the chart's manifests with, each from a commit that never changes.

    python e2e/kubernetes/schemas.py

downloads those that are missing. The test reads them from disk and asks no server, so a run fails for the chart alone.
Standard library only.
"""

import json
import os
import sys
import time
import urllib.request
from pathlib import Path

KUBERNETES = "1.31.0"
# Neither repository has releases: a newer pin is a newer commit of its default branch.
SOURCES = {
    "kubernetes": "https://raw.githubusercontent.com/yannh/kubernetes-json-schema/8f3a9bddccbbf525cf0ec3580f752659011e1fa8",
    "resources": "https://raw.githubusercontent.com/datreeio/CRDs-catalog/c8d113b36f975e6aa942b34a80a2074d242dea08",
}
# What the chart renders, as each repository names it.
SCHEMAS = {
    "kubernetes": [
        "configmap-v1",
        "deployment-apps-v1",
        "horizontalpodautoscaler-autoscaling-v2",
        "ingress-networking-v1",
        "job-batch-v1",
        "networkpolicy-networking-v1",
        "poddisruptionbudget-policy-v1",
        "secret-v1",
        "service-v1",
        "serviceaccount-v1",
        "statefulset-apps-v1",
    ],
    "resources": ["gateway.networking.k8s.io/httproute_v1", "monitoring.coreos.com/servicemonitor_v1"],
}
# Named after the pins, so another pin never finds the files of the last one.
PINS = "-".join([KUBERNETES, *(source.rsplit("/", 1)[1][:12] for source in SOURCES.values())])
FOLDER = Path(os.environ.get("KAESO_KUBERNETES_SCHEMAS") or Path.home() / ".cache" / "kaeso" / "kubernetes-schemas") / PINS
WAITS = [5, 15, 45, 90]


def files() -> dict[str, str]:
    """Each schema's place in FOLDER and its address."""
    version = f"v{KUBERNETES}-standalone-strict"
    return {
        **{f"kubernetes/{name}.json": f"{SOURCES['kubernetes']}/{version}/{name}.json" for name in SCHEMAS["kubernetes"]},
        **{f"resources/{name}.json": f"{SOURCES['resources']}/{name}.json" for name in SCHEMAS["resources"]},
    }


def missing() -> list[str]:
    return [name for name in files() if not (FOLDER / name).is_file()]


def fetch(url: str, waits: list[int] = WAITS) -> bytes:
    for wait in [*waits, None]:
        try:
            with urllib.request.urlopen(url, timeout=30) as reply:
                body = reply.read()
            json.loads(body)
            return body
        except (OSError, ValueError) as error:
            if wait is None:
                raise SystemExit(f"{url}: {error}") from error
            print(f"{url}: {error}; again in {wait} seconds", file=sys.stderr)
            time.sleep(wait)
    raise AssertionError


def main() -> None:
    for name in missing():
        body = fetch(files()[name])
        place = FOLDER / name
        place.parent.mkdir(parents=True, exist_ok=True)
        # A download cut short never looks like a schema.
        part = place.with_suffix(".part")
        part.write_bytes(body)
        part.replace(place)
        print(f"{name} ({len(body)} bytes)")
    print(f"{len(files())} schemas in {FOLDER}")


if __name__ == "__main__":
    main()
