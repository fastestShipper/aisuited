"""Measure the Linux app and its child WebKit processes after the main window appears."""
import argparse
import json
import os
import subprocess
import time
from pathlib import Path

def processes(root):
    all_processes = {}
    for item in Path("/proc").glob("[0-9]*"):
        try:
            fields = (item / "stat").read_text().rsplit(")", 1)[1].split()
            all_processes[int(item.name)] = (int(fields[1]), int(fields[11]) + int(fields[12]))
        except (OSError, ValueError, IndexError):
            continue
    descendants = {root}
    while True:
        children = {p for p, (parent, _) in all_processes.items() if parent in descendants}
        if children <= descendants:
            break
        descendants.update(children)
    return {p: all_processes[p][1] for p in descendants if p in all_processes}

def memory(pids):
    total = 0
    for pid in pids:
        try:
            for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
                if line.startswith("Pss:"):
                    total += int(line.split()[1])
                    break
        except FileNotFoundError:
            continue
    return total

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    start = time.monotonic()
    with subprocess.Popen([args.binary.resolve()]) as app:
        try:
            for _ in range(300):
                win = subprocess.run(["xdotool","search","--onlyvisible","--name","^aiSuited( |$)"],capture_output=True)
                if win.returncode == 0: break
                if app.poll() is not None: raise RuntimeError("La app terminó antes de mostrar la ventana.")
                time.sleep(.1)
            else:
                raise TimeoutError("No apareció la ventana.")
            first_window_s = time.monotonic()-start
            time.sleep(5)
            initial = processes(app.pid)
            pss_initial = memory(initial)
            begin = time.monotonic()
            time.sleep(args.seconds)
            final = processes(app.pid)
            elapsed = time.monotonic()-begin
            if app.poll() is not None or set(initial) != set(final):
                raise RuntimeError("Cambió el conjunto de procesos durante la medición. Repetir.")
            ticks = sum(final.values())-sum(initial.values())
            result = dict(first_window_seconds=round(first_window_s,3),idle_seconds=round(elapsed,2),
                          idle_cpu_percent_one_core=round(100*ticks/os.sysconf("SC_CLK_TCK")/elapsed,3),
                          initial_pss_mib=round(pss_initial/1024,2), final_pss_mib=round(memory(final)/1024,2),
                          process_count=len(final),binary_bytes=args.binary.stat().st_size)
            args.output.write_text(json.dumps(result,indent=2)+"\n")
            print(json.dumps(result),flush=True)
        finally:
            app.terminate()
            try: app.wait(timeout=5)
            except subprocess.TimeoutExpired: app.kill()
if __name__=="__main__": main()
