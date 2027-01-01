"""Checks the retained memory of a running simulator across a restart, over Modbus TCP.

    python scripts/pump_network/restart_check.py before --port 5029 --state state.json   sets values and notes them
    (restart the simulator)
    python scripts/pump_network/restart_check.py after --port 5029 --state state.json    compares, puts the setpoints back

`--lost 10` allows for a simulator that was killed: what it did in the last seconds may be missing.
"""

import argparse
import json
import pathlib
import sys
import time

from modbus_check import STATIONS, Client, Plant, check, failures, value

COUNTERS = ["Pumps.P1.Starts", "Pumps.P2.Starts", "Pumps.P1.RunSeconds", "Pumps.P2.RunSeconds", "PumpedVolume_m3", "InflowVolume_m3"]
CHANGED = {"Setpoints.Start_cm": 37, "Setpoints.High_cm": 11, "Setpoints.OwnInflow_lps": 3}


def before(plant, file, settle):
    for s in STATIONS:
        for name, more in CHANGED.items():
            plant.set(s, name, plant.get(s, name) + more)
    plant.set("PS-02", "Commands.P2Withdraw", 1)
    plant.set("PS-04", "Commands.Manual", 1)
    plant.set("PS-04", "Commands.P1On", 1)
    plant.set("PS-06", "Commands.SimRain", 1)
    time.sleep(settle)
    file.write_text(json.dumps(dict(at=time.time(), blocks={s: plant.block(s) for s in STATIONS})), encoding="utf-8")
    check(True, "values set and noted")


def after(plant, file, lost):
    state = json.loads(file.read_text(encoding="utf-8"))
    ran = plant.get("PS-01", "Heartbeat")
    pause = time.time() - state["at"]
    print(f"       {pause:.1f} s since the values were noted, {ran} s in RUN")
    watched = {s: [plant.block(s)] for s in STATIONS}
    begin = time.monotonic()
    while time.monotonic() - begin < 12:
        for s in STATIONS:
            watched[s].append(plant.block(s))
        time.sleep(0.2)
    for s, blocks in watched.items():
        old, first, last = state["blocks"][s], blocks[0], blocks[-1]
        check(all(value(first, n) == value(old, n) for n in CHANGED), f"{s}: setpoints as before")
        for name in COUNTERS:
            change = value(first, name) - value(old, name)
            check(-lost <= change <= pause + 1, f"{s}: {name} {value(old, name)} -> {value(first, name)}")
        # As much as the inflow and two pumps can change meanwhile.
        area = 3.1416 * (STATIONS[s]["diameterMm"] / 1000) ** 2 / 4
        most = (pause + lost + ran + 2) * max(value(old, "EffectiveInflow_lps") + 60, STATIONS[s]["pumpFlowBoth"]) / 10 / area + 5
        check(abs(value(first, "Level_cm") - value(old, "Level_cm")) <= most, f"{s}: level {value(old, 'Level_cm')} -> {value(first, 'Level_cm')} mm")
        for p in ("P1", "P2"):
            runs = [value(b, f"Pumps.{p}.Running") for b in blocks]
            early = [b for b in blocks if value(b, "Heartbeat") < 4 and value(b, f"Pumps.{p}.Running")]
            begins = sum(b > a for a, b in zip(runs, runs[1:]))
            counted = value(last, f"Pumps.{p}.Starts") - value(first, f"Pumps.{p}.Starts")
            check(not early and counted == begins, f"{s}: {p} not before the supply is ready, {begins} starts seen, {counted} counted")
        check(not value(last, "Alarms.Setpoints") and value(last, "State.ProbeOk"), f"{s}: no alarm of setpoints, probe works")
    get = lambda s, name: value(watched[s][-1], name)
    check(get("PS-02", "Pumps.P2.Withdrawn") == 1, "PS-02: P2 is still withdrawn")
    check(get("PS-04", "Mode") == 1 and get("PS-04", "Commands.P1On") == 0 and not get("PS-04", "Pumps.P1.Running"), "PS-04: still manual mode, no pump by itself")
    check(get("PS-06", "Commands.SimRain") == 0, "PS-06: the simulated rain is over")
    check(plant.client.read(0, 1)[0] == 1, "RUN")
    for s in STATIONS:
        for name, more in CHANGED.items():
            plant.set(s, name, plant.get(s, name) - more)
    plant.set("PS-02", "Commands.P2Withdraw", 0)
    plant.set("PS-04", "Commands.Manual", 0)


def main():
    options = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    options.add_argument("step", choices=["before", "after"])
    options.add_argument("--port", type=int, required=True)
    options.add_argument("--state", type=pathlib.Path, required=True)
    options.add_argument("--settle", type=float, default=15, help="seconds before the values are noted")
    options.add_argument("--lost", type=float, default=0)
    given = options.parse_args()
    for _ in range(60):
        try:
            plant = Plant(Client("127.0.0.1", given.port))
            break
        except OSError:
            time.sleep(0.5)
    else:
        sys.exit("no Modbus server")
    if given.step == "before":
        before(plant, given.state, given.settle)
    else:
        after(plant, given.state, given.lost)
    print(f"{len(failures)} failed" if failures else "all as before")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
