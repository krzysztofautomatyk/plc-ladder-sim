"""Checks a running simulator with siec_pompowni.plcproj over real Modbus TCP, with a client of its own.

    python scripts/pump_network/modbus_check.py --minutes 15            watch, then commands, faults and setpoints
    python scripts/pump_network/modbus_check.py --minutes 15 --watch    only watch: changes nothing

It reads the registers that contract.json names and needs nothing but Python. At the end the setpoints are as before.
Exit code 1: something is not as the contract says.
"""

import argparse
import collections
import json
import math
import pathlib
import socket
import statistics
import struct
import sys
import time

DOC = json.loads((pathlib.Path(__file__).parent / "contract.json").read_text(encoding="utf-8"))
STATIONS = {s["id"]: s for s in DOC["stations"]}
SIGNALS = {s["name"]: s for s in DOC["signals"]}
failures = []


def check(good, text):
    print(f"{'ok    ' if good else 'FAILED'} {text}", flush=True)
    if not good:
        failures.append(text)


class Refused(Exception):
    """An exception of Modbus; `code` is its number."""

    def __init__(self, code):
        super().__init__(f"Modbus exception {code}")
        self.code = code


class Client:
    def __init__(self, host, port):
        self.socket = socket.create_connection((host, port), 5)
        self.number = 0

    def _exactly(self, n):
        data = b""
        while len(data) < n:
            part = self.socket.recv(n - len(data))
            if not part:
                raise ConnectionError("closed by the server")
            data += part
        return data

    def ask(self, pdu):
        self.number = self.number % 65535 + 1
        self.socket.sendall(struct.pack(">HHHB", self.number, 0, len(pdu) + 1, DOC["plc"]["unitId"]) + pdu)
        number, _, length, _ = struct.unpack(">HHHB", self._exactly(7))
        answer = self._exactly(length - 1)
        if number != self.number:
            raise ConnectionError("an answer to another question")
        if answer[0] & 0x80:
            raise Refused(answer[1])
        return answer

    def read(self, start, count, function=3):
        answer = self.ask(struct.pack(">BHH", function, start, count))
        return struct.unpack(f">{count}H", answer[2:])

    def write(self, at, value):
        self.ask(struct.pack(">BHH", 6, at, value))

    def write_many(self, at, values):
        self.ask(struct.pack(f">BHHB{len(values)}H", 16, at, len(values), 2 * len(values), *values))


def value(block, name):
    s = SIGNALS[name]
    word = block[s["offset"]]
    if "bit" in s:
        return word >> s["bit"] & 1
    return word << 16 | block[s["offset"] + 1] if s["type"] == "uint32" else word


class Plant:
    def __init__(self, client):
        self.client = client

    def block(self, station):
        return self.client.read(STATIONS[station]["base"], 100)

    def get(self, station, name):
        return value(self.block(station), name)

    def set(self, station, name, number):
        self.client.write(STATIONS[station]["base"] + SIGNALS[name]["offset"], number)

    def until(self, station, text, done, limit=30):
        begin = time.monotonic()
        while time.monotonic() - begin < limit:
            if done(self.block(station)):
                return check(True, f"{station}: {text} ({time.monotonic() - begin:.1f} s)")
            time.sleep(0.2)
        return check(False, f"{station}: {text}, not within {limit} s")


def watch(plant, seconds):
    """One sample for every step of the heartbeat of each station."""
    print(f"watching for {seconds / 60:.1f} min", flush=True)
    rows = {s: {} for s in STATIONS}
    status, scans, heartbeats = [], [], []
    begin = time.monotonic()
    first = plant.client.read(0, 8)
    while time.monotonic() - begin < seconds:
        due = time.monotonic() + 0.4
        iw = plant.client.read(0, 8)
        status.append(iw[0])
        scans.append(iw[4])
        for s in STATIONS:
            block = plant.block(s)
            rows[s].setdefault(value(block, "Heartbeat"), block)
        heartbeats.append((time.monotonic(), value(block, "Heartbeat")))
        time.sleep(max(0, due - time.monotonic()))
    last, took = plant.client.read(0, 8), time.monotonic() - begin
    count = lambda iw: iw[3] << 16 | iw[2]
    check(set(status) == {1}, f"state RUN in all {len(status)} samples")
    scans.sort()
    print(f"       {(count(last) - count(first)) / took:.2f} scans/s, scan time: median {statistics.median(scans) / 1000:.2f} ms, "
          f"99 % {scans[len(scans) * 99 // 100] / 1000:.2f} ms, longest {scans[-1] / 1000:.2f} ms")
    beats = (heartbeats[-1][1] - heartbeats[0][1]) % 65536
    real = heartbeats[-1][0] - heartbeats[0][0]
    check(abs(beats - real) <= 2, f"heartbeat {beats} in {real:.1f} s of the clock")
    series = {}
    for s, found in rows.items():
        keys = list(found)
        gaps = sum((b - a) % 65536 != 1 for a, b in zip(keys, keys[1:]))
        check(gaps == 0, f"{s}: {len(keys)} seconds without a gap")
        series[s] = found
    for s in STATIONS:
        balance(s, list(series[s].values()))
    for s, data in STATIONS.items():
        if data["to"] in STATIONS:
            link(series, s)
    return series


def balance(s, blocks):
    data, get = STATIONS[s], lambda name: [value(b, name) for b in blocks]
    litres_per_mm = math.pi * (data["diameterMm"] / 1000) ** 2 / 4
    level = get("Level_cm")
    came, gone = sum(get("EffectiveInflow_lps")[1:]) / 10, sum(get("Outflow_lps")[1:]) / 10 + sum(get("OverflowFlow_lps")[1:]) / 10
    stored = (level[-1] - level[0]) * litres_per_mm
    error = abs(came - gone - stored) / max(came, 1) * 100
    counted = (value(blocks[-1], "InflowVolume_m3") - value(blocks[0], "InflowVolume_m3")) * 100
    demand = get("State.Demand")
    runs = sum(b > a for a, b in zip(demand, demand[1:]))
    starts = [get(f"Pumps.P{p}.Starts") for p in (1, 2)]
    check(error < 1, f"{s}: in {came:.0f} l, out {gone:.0f} l, tank {stored:+.0f} l, error {error:.2f} %")
    check(abs(counted - came) <= 100 + came / 100, f"{s}: counter of the inflow {counted} l")
    check(1 in demand and 0 in demand, f"{s}: pumps and rests, {runs} calls, starts P1 +{starts[0][-1] - starts[0][0]}, P2 +{starts[1][-1] - starts[1][0]}, "
          f"level {min(level)} to {max(level)} mm")


def link(series, s):
    """The receiver gets what its senders have pumped, each after the time of its pipe."""
    to = STATIONS[s]["to"]
    senders = [x for x, d in STATIONS.items() if d["to"] == to]
    if s != senders[0]:
        return
    wrong = compared = 0
    peak = collections.Counter()
    for beat, block in series[to].items():
        sent = [series[x].get((beat - STATIONS[x]["delayS"]) % 65536) for x in senders]
        if None in sent:
            continue
        compared += 1
        flows = [value(b, "Outflow_lps") for b in sent]
        wrong += value(block, "NetworkInflow_lps") != sum(flows)
        peak.update(x for x, flow in zip(senders, flows) if flow)
    names = " + ".join(f"{x} ({STATIONS[x]['delayS']} s)" for x in senders)
    check(compared > 30 and not wrong, f"{names} -> {to}: {compared} seconds compared, {wrong} differ, with flow: {dict(peak)}")


def protected(plant):
    writable = {s["offset"] for s in SIGNALS.values() if s["access"] == "read_write"}
    accepted = []
    for at in [*range(0, 8), *(d["base"] + o for d in STATIONS.values() for o in range(100) if o not in writable), 50, 900, 2048]:
        try:
            plant.client.write(at, 1)
            accepted.append(at)
        except Refused:
            pass
    check(not accepted, f"registers that only the PLC writes refuse a client {accepted or ''}")
    try:
        plant.client.write_many(STATIONS["PS-01"]["base"] + 38, [1, 1, 600, 1200])
        check(False, "a block that begins in protected registers is refused")
    except Refused:
        check(plant.get("PS-01", "Setpoints.Stop_cm") == 600, "a block that begins in protected registers is refused whole")


def commands(plant, stations=STATIONS):
    """Every command, fault and setpoint of these stations."""
    alarm = lambda name: lambda b: value(b, name) == 1
    clear = lambda name: lambda b: value(b, name) == 0
    quiet = lambda b: value(b, "Alarms.Any") == 0
    for s in stations:
        put = lambda name, number: plant.set(s, name, number)
        before = plant.block(s)
        put("Commands.Manual", 1)
        plant.until(s, "manual mode", lambda b: value(b, "Mode") == 1 and not value(b, "State.Auto"))
        for p in ("P1", "P2"):
            other = "P2" if p == "P1" else "P1"
            put(f"Commands.{other}On", 0)
            put(f"Commands.{p}On", 1)
            plant.until(s, f"{p} by hand", lambda b: value(b, f"Pumps.{p}.Running") and value(b, f"Pumps.{p}.Flow_lps") and value(b, f"Pumps.{p}.Current_A"))
            put(f"Commands.Sim{p}Clog", 1)
            plant.until(s, f"{p} clogged", alarm(f"Pumps.{p}.Blocked"))
            put(f"Commands.Sim{p}Clog", 0)
            plant.until(s, f"{p} free again", clear(f"Pumps.{p}.Blocked"))
            put(f"Commands.Sim{p}Fault", 1)
            plant.until(s, f"{p} motor fault stops it", lambda b: value(b, f"Alarms.{p}Motor") and value(b, f"Pumps.{p}.Fault") and not value(b, f"Pumps.{p}.Running") and value(b, "Outputs.Horn"))
            put("Commands.Mute", 1)
            plant.until(s, "horn muted", clear("Outputs.Horn"))
            put("Commands.Mute", 0)
            put("Commands.Ack", 1)
            plant.until(s, "acknowledged, command taken back", lambda b: not value(b, "Alarms.Unacknowledged") and not value(b, "Commands.Ack"))
            put(f"Commands.Sim{p}Fault", 0)
            put("Commands.Reset", 1)
            plant.until(s, f"{p} fault reset, command taken back", lambda b: not value(b, f"Pumps.{p}.Fault") and not value(b, "Commands.Reset"))
            put(f"Commands.{p}Withdraw", 1)
            plant.until(s, f"{p} withdrawn", lambda b: value(b, f"Pumps.{p}.Withdrawn") and not value(b, f"Pumps.{p}.Ready"))
            put(f"Commands.{p}Withdraw", 0)
            plant.until(s, f"{p} back", lambda b: value(b, f"Pumps.{p}.Ready"))
        put("Commands.Manual", 0)
        plant.until(s, "automatic mode", alarm("State.Auto"))
        put("Commands.SimProbeFault", 1)
        plant.until(s, "probe fault", lambda b: value(b, "Alarms.Probe") and value(b, "State.Emergency") and not value(b, "State.ProbeOk"))
        put("Commands.SimProbeFault", 0)
        plant.until(s, "probe back", lambda b: not value(b, "Alarms.Probe") and value(b, "State.ProbeOk"))
        put("Commands.SimPowerLoss", 1)
        plant.until(s, "power lost", lambda b: value(b, "Alarms.Power") and not value(b, "State.PowerReady") and not value(b, "Pumps.P1.Running") and not value(b, "Pumps.P2.Running"))
        put("Commands.SimPowerLoss", 0)
        plant.until(s, "power back", lambda b: not value(b, "Alarms.Power") and value(b, "State.PowerReady"))
        dry = plant.get(s, "OwnInflow_lps")
        put("Commands.SimRain", 1)
        plant.until(s, "rain", lambda b: value(b, "OwnInflow_lps") >= 3 * dry - 5)
        put("Commands.SimRain", 0)
        plant.until(s, "rain is over", lambda b: value(b, "OwnInflow_lps") <= dry + 2)
        for name, number in (("Setpoints.Start_cm", 65535), ("Setpoints.Stop_cm", 0), ("Setpoints.Join_cm", 0), ("Setpoints.High_cm", 65535), ("Setpoints.Overflow_cm", 65535),
                             ("Setpoints.P1CurrentNom_A", 0), ("Setpoints.P1CurrentTol_A", 65535), ("Setpoints.P2CurrentNom_A", 65535), ("Setpoints.P2CurrentTol_A", 0), ("Setpoints.OwnInflow_lps", 65535)):
            good = value(before, name)
            put(name, number)
            plant.until(s, f"{name} = {number} is an alarm", alarm("Alarms.Setpoints"))
            put(name, good + 1)
            plant.until(s, f"{name} = {good + 1} is taken", lambda b: value(b, name) == good + 1 and not value(b, "Alarms.Setpoints"))
            put(name, good)
        check(plant.client.read(0, 1)[0] == 1, f"{s}: the controller still runs")
        plant.until(s, "no alarm is left", quiet, 120)


def no_pump(plant):
    """Both pumps of every station out of work, until the alarm after 90 s, and back. Start level so low that it calls at once."""
    for s in STATIONS:
        for p in (1, 2):
            plant.set(s, f"Commands.P{p}Withdraw", 1)
        level = plant.get(s, "Level_cm")
        plant.set(s, "Setpoints.Stop_cm", 100)
        plant.set(s, "Setpoints.Start_cm", min(level - 50, STATIONS[s]["startMm"]))
    time.sleep(85)
    for s in STATIONS:
        plant.until(s, "no pump for 90 s", lambda b: value(b, "Alarms.NoPump") == 1)
        plant.set(s, "Setpoints.Stop_cm", STATIONS[s]["stopMm"])
        plant.set(s, "Setpoints.Start_cm", STATIONS[s]["startMm"])
        for p in (1, 2):
            plant.set(s, f"Commands.P{p}Withdraw", 0)
    for s in STATIONS:
        plant.until(s, "pumps again", lambda b: value(b, "Alarms.NoPump") == 0)


def flood(plant, s="PS-01"):
    """Rain on an inflow that the pumps cannot take: both pumps, high level, overflow; then by hand to the dry run."""
    plant.set(s, "Setpoints.OwnInflow_lps", 300)
    plant.set(s, "Commands.SimRain", 1)
    plant.until(s, "both pumps", lambda b: value(b, "State.Join") and value(b, "Pumps.P1.Running") and value(b, "Pumps.P2.Running"), 300)
    plant.until(s, "high level, upper float", lambda b: value(b, "Alarms.HighLevel") and value(b, "Floats.High") and value(b, "State.OverflowSignal"), 300)
    plant.until(s, "overflow", lambda b: value(b, "Alarms.Overflow") and value(b, "OverflowFlow_lps"), 300)
    plant.set(s, "Commands.SimRain", 0)
    plant.set(s, "Setpoints.OwnInflow_lps", 0)
    plant.until(s, "overflow ends", lambda b: not value(b, "Alarms.Overflow"), 300)
    plant.set(s, "Commands.Manual", 1)
    plant.set(s, "Commands.P1On", 1)
    plant.set(s, "Commands.P2On", 1)
    plant.until(s, "dry run stops the pumps", lambda b: value(b, "Alarms.DryRun") and not value(b, "Pumps.P1.Running") and not value(b, "Commands.P1On"), 400)
    plant.set(s, "Commands.Manual", 0)
    plant.set(s, "Setpoints.OwnInflow_lps", STATIONS[s]["ownInflow"])
    plant.until(s, "end of the dry run", lambda b: not value(b, "Alarms.DryRun") and value(b, "Floats.Low"), 300)


def main():
    options = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    options.add_argument("--host", default=DOC["plc"]["host"])
    options.add_argument("--port", type=int, default=DOC["plc"]["port"])
    options.add_argument("--minutes", type=float, default=15)
    options.add_argument("--watch", action="store_true", help="only read")
    options.add_argument("--stations", nargs="*", help="commands of these stations only, to run parts side by side; no watching")
    given = options.parse_args()
    plant = Plant(Client(given.host, given.port))
    if given.stations:
        commands(plant, given.stations)
        print(f"{len(failures)} failed" if failures else "all as in the contract")
        return 1 if failures else 0
    watch(plant, given.minutes * 60)
    if not given.watch:
        protected(plant)
        commands(plant)
        no_pump(plant)
        flood(plant)
        check(plant.client.read(0, 1)[0] == 1, "RUN at the end")
    print(f"{len(failures)} failed" if failures else "all as in the contract")
    return 1 if failures else 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
