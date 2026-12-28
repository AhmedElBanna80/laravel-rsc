#!/usr/bin/env python3
"""Orders the open items of docs/sprints/backlog.json for the next sprint.

Jev (https://typesafe.ai) judges each item on its own; the weights are below, and the sum is made
here. What an item needs comes first. Sends the texts of the backlog to TypeSafe, and nothing else.

    scripts/plan-sprint.py [--capacity 8]
"""
import argparse, json, pathlib, subprocess, sys

BACKLOG = pathlib.Path(__file__).parent.parent / "docs/sprints/backlog.json"

SCORES = {
    "value": ("How much does `item` help a developer who builds an app with `product`?",
              ["Nice to have; most would not notice it", "Saves some effort now and then",
               "Removes a problem that most of them meet", "Without it, many would give up on `product`"]),
    "often": ("How often does a developer who uses `product` profit from `item`?",
              ["Once, or never", "A few times in a project", "Every week", "Every time they work on it"]),
    "size": ("How much work is `item` for one experienced developer?",
             ["A small change in one place", "A feature with tests, in a few files", "A large feature in several parts of the system",
              "A project of its own"]),
}
# Jev is not asked what would happen without an item: it answers that badly for all of them.
YES_OR_NO = {
    "lesson": "Does something in `lessons` show that `item` is needed?",
    "protects": "Is the purpose of `item` to protect the data of visitors or to stop attackers?",
}
WEIGHTS = {"value": 3, "often": 2, "lesson": 2, "protects": 2}


def ask(product, lessons, item):
    command = ["jev", "ask", "--json", "--field", "product=" + json.dumps(product),
               "--field", "lessons=" + json.dumps(lessons), "--field", "item=" + json.dumps(item)]
    for name, question in YES_OR_NO.items():
        command += ["--noul", name, question]
    for name, (question, levels) in SCORES.items():
        command += ["--score", name, question, *levels]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"jev: {done.stderr.strip()[:400]}")
    answers = json.loads(done.stdout)["answers"]
    return {name: answers[name]["score"] / 3 for name in SCORES} | {name: answers[name]["noul"] for name in YES_OR_NO}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--capacity", type=float, default=8, help="points of work in a sprint; the last item may go over it")
    capacity = parser.parse_args().capacity
    backlog = json.loads(BACKLOG.read_text())
    items = backlog["items"]
    rows = {}
    for name, item in items.items():
        if item["state"] != "open":
            continue
        judged = ask(backlog["product"], backlog["lessons"], item["text"])
        gain = sum(WEIGHTS[key] * judged[key] for key in WEIGHTS)
        points = 1 + 3 * judged["size"]
        rows[name] = judged | {"points": points, "priority": gain / points ** 0.5}

    ranked = sorted(rows, key=lambda name: -rows[name]["priority"])
    chosen, used = [], 0.0
    for name in ranked:
        needed = [need for need in items[name].get("needs", []) if need in rows and need not in chosen]
        cost = sum(rows[each]["points"] for each in [*needed, name] if each not in chosen)
        if used >= capacity:
            break
        if name not in chosen:
            chosen += [*needed, name]
            used += cost
    print(f"{'item':22}{'value':>7}{'often':>7}{'lesson':>8}{'protects':>10}{'points':>8}{'priority':>10}")
    for name in ranked:
        row = rows[name]
        mark = "*" if name in chosen else " "
        print(f"{mark}{name:21}{row['value']:7.2f}{row['often']:7.2f}{row['lesson']:8.2f}{row['protects']:10.2f}{row['points']:8.1f}{row['priority']:10.2f}")
    print(f"\n* for {capacity:g} points: {', '.join(chosen)} ({used:.1f})")


main()
