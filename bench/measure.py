#!/usr/bin/env python3
"""
Compares the memory and size of the Electrust demo against the same demo in Electron.

Both apps render packages/app-ui/src/App.tsx in an 800x600 window. The script launches
each one, samples the memory of its whole process tree at fixed times, closes it, and
prints a Markdown table. Electron runs several processes (main, renderer, GPU, ...) and
all of them are summed; Electrust runs one.

Memory metric:
  macOS  physical footprint (`footprint`), what Activity Monitor shows as "Memory".
  Linux  PSS from /proc/<pid>/smaps_rollup, which splits shared pages fairly.

Usage (from the repo root):
  python3 bench/measure.py                  # build both, sample at 5 s and 30 s
  python3 bench/measure.py --at 5 15 60     # other sample times, in seconds
  python3 bench/measure.py --skip-build     # reuse existing builds
  python3 bench/measure.py --only electrust
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "bench" / "electron-baseline"
ELECTRUST_BIN = ROOT / "target" / "release" / ("electrust.exe" if os.name == "nt" else "electrust")
ELECTRUST_BUNDLE = ROOT / "packages" / "app-ui" / "dist" / "app.js"
MiB = 1024 * 1024


def run(cmd: list[str], cwd: Path = ROOT) -> str:
    print(f"$ {' '.join(cmd)}", file=sys.stderr)
    return subprocess.run(cmd, cwd=cwd, check=True, text=True, stdout=subprocess.PIPE).stdout


def build(targets: list[str]) -> None:
    if "electrust" in targets:
        run(["pnpm", "build"])
        run(["cargo", "build", "--release", "-p", "app-shell"])
    if "electron" in targets:
        if not (BASELINE / "node_modules").exists():
            run(["pnpm", "install"], cwd=BASELINE)
        run(["pnpm", "build"], cwd=BASELINE)


def electron_binary() -> Path:
    out = run(["node", "-e", "process.stdout.write(require('electron'))"], cwd=BASELINE)
    return Path(out.strip())


# ---- Process tree and memory -------------------------------------------------------


def descendants(pid: int) -> list[int]:
    """`pid` plus every process below it."""
    table = run(["ps", "-A", "-o", "pid=,ppid="]) if os.name != "nt" else ""
    children: dict[int, list[int]] = {}
    for line in table.splitlines():
        child, parent = (int(x) for x in line.split())
        children.setdefault(parent, []).append(child)
    found, stack = [], [pid]
    while stack:
        current = stack.pop()
        found.append(current)
        stack.extend(children.get(current, []))
    return found


def footprint_macos(pids: list[int]) -> dict[int, tuple[str, int]]:
    """pid -> (process name, physical footprint in bytes)."""
    args = ["footprint", "--noCategories", "-f", "bytes"]
    for pid in pids:
        args += ["-p", str(pid)]
    out = subprocess.run(args, text=True, capture_output=True).stdout
    result: dict[int, tuple[str, int]] = {}
    current: tuple[int, str] | None = None
    for line in out.splitlines():
        header = re.match(r"^(.+?) \[(\d+)\]:", line)
        if header:
            current = (int(header.group(2)), header.group(1).strip())
            continue
        value = re.match(r"^\s+phys_footprint: (\d+) B", line)
        if value and current:
            result[current[0]] = (current[1], int(value.group(1)))
            current = None
    return result


def pss_linux(pids: list[int]) -> dict[int, tuple[str, int]]:
    result: dict[int, tuple[str, int]] = {}
    for pid in pids:
        try:
            name = Path(f"/proc/{pid}/comm").read_text().strip()
            rollup = Path(f"/proc/{pid}/smaps_rollup").read_text()
        except OSError:
            continue  # exited or not readable
        kib = re.search(r"^Pss:\s+(\d+) kB", rollup, re.M)
        if kib:
            result[pid] = (name, int(kib.group(1)) * 1024)
    return result


def memory(pids: list[int]) -> dict[int, tuple[str, int]]:
    system = platform.system()
    if system == "Darwin":
        return footprint_macos(pids)
    if system == "Linux":
        return pss_linux(pids)
    sys.exit(f"memory sampling is not implemented on {system} (macOS and Linux only)")


# ---- Measuring one app -----------------------------------------------------------


def measure(name: str, cmd: list[str], at: list[float]) -> dict:
    print(f"\n== {name}: {' '.join(cmd)}", file=sys.stderr)
    proc = subprocess.Popen(cmd, cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    start = time.monotonic()
    samples = []
    try:
        for t in sorted(at):
            time.sleep(max(0.0, start + t - time.monotonic()))
            if proc.poll() is not None:
                sys.exit(f"{name} exited early with code {proc.returncode}")
            usage = memory(descendants(proc.pid))
            total = sum(bytes_ for _, bytes_ in usage.values())
            samples.append(
                {
                    "at_s": t,
                    "total_bytes": total,
                    "processes": [
                        {"pid": pid, "name": n, "bytes": b} for pid, (n, b) in sorted(usage.items())
                    ],
                }
            )
            print(f"  t={t:>5.1f}s  {total / MiB:8.1f} MiB  ({len(usage)} processes)", file=sys.stderr)
    finally:
        proc.send_signal(signal.SIGTERM)
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
    return {"name": name, "samples": samples}


def tree_size(path: Path) -> int:
    if path.is_file():
        return path.stat().st_size
    return sum(p.stat().st_size for p in path.rglob("*") if p.is_file() and not p.is_symlink())


def app_bundle(binary: Path) -> Path:
    """The directory to size for Electron: the .app on macOS, `dist/` elsewhere."""
    for parent in binary.parents:
        if parent.suffix == ".app":
            return parent
    return binary.parent


# ---- Report ------------------------------------------------------------------------


def report(results: list[dict], sizes: dict[str, tuple[int, int]]) -> str:
    times = sorted({s["at_s"] for r in results for s in r["samples"]})
    head = "| App | " + " | ".join(f"Memory @ {t:g} s" for t in times) + " | Processes | Runtime size | App bundle |"
    rule = "|---" * (len(times) + 4) + "|"
    rows = [head, rule]
    for r in results:
        by_time = {s["at_s"]: s for s in r["samples"]}
        mem = [f"{by_time[t]['total_bytes'] / MiB:.1f} MiB" if t in by_time else "-" for t in times]
        procs = len(r["samples"][-1]["processes"]) if r["samples"] else 0
        runtime, bundle = sizes[r["name"]]
        rows.append(
            f"| {r['name']} | " + " | ".join(mem) + f" | {procs} | {runtime / MiB:.1f} MiB | {bundle / 1024:.0f} KiB |"
        )
    if len(results) == 2 and all(r["samples"] for r in results):
        a, b = (r["samples"][-1]["total_bytes"] for r in results)
        if a and b:
            rows.append(f"\nAt {times[-1]:g} s, {results[1]['name']} uses {b / a:.1f}x the memory of {results[0]['name']}.")
    return "\n".join(rows)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--at", type=float, nargs="+", default=[5, 30], help="sample times in seconds")
    parser.add_argument("--only", choices=["electrust", "electron"], help="measure a single app")
    parser.add_argument("--skip-build", action="store_true", help="reuse existing builds")
    parser.add_argument("--json", type=Path, help="also write the raw samples to this file")
    args = parser.parse_args()

    targets = [args.only] if args.only else ["electrust", "electron"]
    if not args.skip_build:
        build(targets)
    if platform.system() == "Darwin" and not shutil.which("footprint"):
        sys.exit("`footprint` not found (it ships with macOS)")

    results, sizes = [], {}
    if "electrust" in targets:
        results.append(measure("Electrust", [str(ELECTRUST_BIN), str(ELECTRUST_BUNDLE)], args.at))
        sizes["Electrust"] = (tree_size(ELECTRUST_BIN), tree_size(ELECTRUST_BUNDLE))
    if "electron" in targets:
        binary = electron_binary()
        results.append(measure("Electron", [str(binary), str(BASELINE)], args.at))
        sizes["Electron"] = (tree_size(app_bundle(binary)), tree_size(BASELINE / "dist"))

    print()
    print(report(results, sizes))
    if args.json:
        args.json.write_text(json.dumps({"platform": platform.platform(), "results": results}, indent=2))


if __name__ == "__main__":
    main()
