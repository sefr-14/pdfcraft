"""List an application's top-level windows as AT-SPI exposes them, with the names in each one's tree.

Prints JSON: [{"window": <window name>, "names": [<every non-empty accessible name in it>]}, ...]
for the first application on the accessibility bus whose name contains APP (case-insensitive);
[] when there is none. Walks at most MAX_NODES nodes per window.

Usage: python3.12 atspi_windows.py <app name part>   (needs pyatspi; runs on the session's
accessibility bus)
"""

import json
import sys

import pyatspi

MAX_NODES = 5000


def names(node, out, budget):
    stack = [node]
    while stack and budget[0] > 0:
        n = stack.pop()
        budget[0] -= 1
        try:
            if n.name:
                out.append(n.name)
            stack.extend(n[i] for i in range(n.childCount))
        except Exception:  # a node going away while it is read
            continue


def main() -> int:
    want = sys.argv[1].lower()
    desktop = pyatspi.Registry.getDesktop(0)
    result = []
    for i in range(desktop.childCount):
        app = desktop[i]
        if app is None or want not in (app.name or "").lower():
            continue
        for j in range(app.childCount):
            win = app[j]
            found = []
            names(win, found, [MAX_NODES])
            result.append({"window": win.name, "names": found})
        break
    print(json.dumps(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
