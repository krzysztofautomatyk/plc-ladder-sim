"""Builds programs/siec_pompowni.plcproj from contract.json: eight pumping stations that pump to one another.

    python scripts/pump_network/build.py            writes the project
    python scripts/pump_network/build.py --check    fails when the project is not what this script makes

contract.json is a copy of the contract with the SCADA system: stations, registers and who pumps to whom.
"""

import hashlib
import json
import pathlib
import sys

from ladder import Tags
from network import main_program, network
from registers import BITS, KEPT, KEPT_MR, WORDS, add_tags, check, ranges, writable
from station import seeds, station

HERE = pathlib.Path(__file__).parent
PROJECT = HERE.parents[1] / "programs" / "siec_pompowni.plcproj"
BLOCK = 100


def modbus_map(doc):
    def entry(key, area, start, length, protected, comment):
        return dict(id=key, enabled=True, mapping_type="direct", symbol_name="", plc_area=area, plc_start=start, plc_bit_offset=0,
                    modbus_table="holding", modbus_start=start, length=length, is_write_protected=protected, comment=comment)

    entries = [entry("iw", "input_reg", 0, 8, True, "IW0-IW7: stan sterownika, licznik skanów, czas skanu")]
    can = writable(doc["signals"])
    for s in doc["stations"]:
        start = 0
        for offset in range(1, BLOCK + 1):
            if offset == BLOCK or (offset in can) != (start in can):
                what = "nastawy i polecenia, zapis" if start in can else "tylko odczyt"
                entries.append(entry(f"{s['id'].lower()}_{start}", "holding", s["base"] + start, offset - start, start not in can,
                                     f"{s['id']} {s['name']}: R{s['base'] + start}-R{s['base'] + offset - 1}, {what}"))
                start = offset
    return dict(entries=entries, identity_fallback=False, write_protect_mode="strict")


def watch_tables(doc, tags, prefixes):
    limits = {s["offset"]: (s["min"], s["max"]) for s in doc["signals"] if s["access"] == "read_write"}
    tag = {s["name"]: s for s in tags.symbols}
    bases = {prefixes[s["id"]]: s["base"] for s in doc["stations"]}

    def table(key, name, columns, sections):
        made = []
        for i, (title, names) in enumerate(sections):
            items = []
            for n in names:
                t = tag[n]
                item = dict(id=f"w_{key}_{i}_{n.lower()}", address=t["address_display"], tagId=t["id"], access="ro")
                offset = t["index"] - bases.get(n[:4], 0)
                if t["area"] == "discrete" or (t["area"] == "holding" and offset in limits):
                    item["access"] = "rw"
                if item["access"] == "rw" and t["area"] == "holding":
                    item["min"], item["max"] = limits[offset]
                if t["area"] in ("coil", "memory_bit", "discrete"):
                    item |= dict(colorId="c01" if t["area"] == "discrete" or n.endswith(("SWIATLO", "DZWIEK")) else "c07", colorWhen="on")
                if n.endswith(("_STAN", "_ALARMY", "_OSTRZEZENIA")):
                    item["format"] = "bin"
                items.append(item)
            made.append(dict(id=f"s_{key}_{i}", name=title, items=items))
        return dict(id=f"wt_{key}", name=name, columns=columns, columnWidths=[230] * columns, sections=made)

    links = []
    for i, s in enumerate(doc["stations"], 1):
        p, to = prefixes[s["id"]], s["to"].replace("-", "")
        links.append((f"{s['id']} {s['name']} → {s['to']} po {s['delayS']} s",
                      [f"{p}_P1_DO_{to}", f"{p}_P2_DO_{to}", f"{p}_TLOCZENIE", f"RURA_{p}_{s['delayS']}S", f"{p}_POZIOM", f"{p}_DOPLYW_RAZEM"]))
    made = [table("siec", "Sieć: kto do kogo tłoczy", 6, links + [(doc["wwtp"]["name"], ["OCZ_DOPLYW"])])]
    for s in doc["stations"]:
        p = prefixes[s["id"]]
        of = lambda lo, hi: [f"{p}_{w[0]}" for o, w in WORDS.items() if lo <= o < hi and len(w) == 2]
        made.append(table(p.lower(), f"{s['id']} {s['name']}", 4, [
            ("Praca", [f"{p}_{x}" for x in ("P1_PRACA", "P2_PRACA", "SWIATLO", "DZWIEK")] + of(4, 10)),
            ("Pomiary i liczniki", of(10, 30)), ("Stany i alarmy, bity", [f"{p}_STAN", f"{p}_ALARMY", f"{p}_OSTRZEZENIA"]),
            ("Nastawy", of(40, 50)), ("Polecenia: 1 = tak", of(70, 78)), ("Symulacja usterek: 1 = tak", of(80, 87)),
            ("Usterki z tego okna", [f"{p}_{x}" for x in ("WE_ZANIK_FAZY", "WE_P1_STYCZNIK_ZLY", "WE_P2_STYCZNIK_ZLY", "WE_P1_WILGOC", "WE_P2_WILGOC")])]))
    return made


def retained(doc, tags):
    """For PLC_SIM_AUTOSTART_RETAIN. The layout changes when a kept register means something else or a tank has another size."""
    words = {s["index"]: s["name"] for s in tags.symbols if s["area"] == "memory_word"}
    flow = [i for i, name in words.items() if name.startswith(("RURA_", "OCZ_DOPLYW", "OCZ_RESZTA", "OCZ_PRZYJETO", "LOS"))]
    flow += [i + 1 for i in flow if words[i] in ("OCZ_PRZYJETO", "LOS")]  # 32 bits
    bases = [s["base"] for s in doc["stations"]]
    kept = dict(holding=ranges(b + o for b in bases for o in KEPT), memory_word=ranges([b + o for b in bases for o in KEPT_MR] + flow))
    tanks = [[s[key] for key in ("id", "diameterMm", "heightMm", "to", "delayS")] for s in doc["stations"]]
    meaning = [kept, tanks, [WORDS[o] for o in sorted(WORDS)], BITS, sorted(words.items())]
    return json.dumps(dict(layout=hashlib.sha256(json.dumps(meaning, ensure_ascii=False).encode()).hexdigest()[:16], **kept), separators=(",", ":"))


def build():
    doc = json.loads((HERE / "contract.json").read_text(encoding="utf-8"))
    check(doc["signals"])
    if doc["plc"]["blockSize"] != BLOCK or [s["base"] for s in doc["stations"]] != [BLOCK * (i + 1) for i in range(len(doc["stations"]))]:
        raise ValueError("the stations do not stand one after another")
    tags = Tags()
    prefixes = {s["id"]: s["id"].replace("-", "") for s in doc["stations"]}
    names = {s["id"]: f"{s['id']} {s['name']}" for s in doc["stations"]} | {doc["wwtp"]["id"]: doc["wwtp"]["name"]}
    main = main_program(tags)
    for s in doc["stations"]:
        add_tags(tags, prefixes[s["id"]], s["base"], s, doc["signals"])
    units = [station(s, i, names[s["to"]], tags, prefixes[s["id"]]) for i, s in enumerate(doc["stations"], 1)]
    units.append(network(doc, tags, prefixes))
    programs = [main.as_json(calls=[f"prog_{u.key}" for u in units], main=True)] + [u.as_json() for u in units]
    programs[0]["program"]["metadata"]["retain"] = retained(doc, tags)
    watch = watch_tables(doc, tags, prefixes)
    return dict(
        schema="plc-ladder-sim-project", version=2, id="prj_siec_pompowni", format="plcproj", savedAt="2027-01-01T00:00:00.000Z",
        name="Sieć pompowni", programs=programs, mainProgramId="main", program=units[0].as_json()["program"], tags=tags.symbols,
        modbusMap=modbus_map(doc),
        memoryConfig=dict(inputs=128, outputs=128, markers=1024, data16=1024, data32=0, internal16=1024, timers=256, counters=64),
        seeds=[x for s in doc["stations"] for x in seeds(s, s["base"])],
        watchTables=watch, activeWatchTableId=watch[0]["id"],
        layout=dict(splitView=True, splitRatio=0.55, watchMode="work", watchDock="docked", watchWidth=720))


def text(project):
    """One line for a network, a tag and a rule, so that a change shows as a short difference."""
    def dump(value, depth):
        flat = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
        if len(flat) < 160 or depth == 0 or not isinstance(value, (dict, list)):
            return flat
        if isinstance(value, dict):
            if "elements" in value or "address_display" in value or "plc_area" in value:
                return flat
            return "{\n" + ",\n".join(f"{json.dumps(k)}:{dump(v, depth - 1)}" for k, v in value.items()) + "\n}"
        return "[\n" + ",\n".join(dump(v, depth - 1) for v in value) + "\n]"
    return dump(project, 12) + "\n"


if __name__ == "__main__":
    made = text(build())
    if "--check" in sys.argv:
        if PROJECT.read_text(encoding="utf-8") != made:
            sys.exit(f"{PROJECT.name} is out of date: run scripts/pump_network/build.py")
    else:
        PROJECT.write_text(made, encoding="utf-8", newline="\n")
    project = json.loads(made)
    print(f"{PROJECT.name}: {len(project['programs'])} programs, {sum(len(p['program']['rungs']) for p in project['programs'])} networks, "
          f"{len(project['tags'])} tags, {len(made) // 1024} KB")
