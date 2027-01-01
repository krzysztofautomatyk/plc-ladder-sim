"""Main with the clock, and SIEC: which pump feeds which station, and when the sewage arrives."""

from ladder import Unit


def main_program(tags):
    for name, address, comment, double in [
        ("TAKT", "M900", "1 przez jeden skan, co sekundę", 0), ("PO_STARCIE", "M901", "Minęło 6 s od uruchomienia", 0),
        ("ZEGAR_KONIEC", "M902", "Zawsze 0: zegar zaczyna od nowa wcześniej", 0),
        ("ZEGAR_MS", "MR900", "Ile ms było na zegarze w poprzednim skanie", 0), ("SKAN_MS", "MR901", "Ile ms trwał ostatni cykl", 0),
        ("UZBIERANE_MS", "MR902", "ms do następnego taktu", 0), ("LOS", "MR904", "Liczba losowa od 0 do 65536", 1)]:
        tags.add(name, address, comment, bool(double))
    tags.add("T0_MS", "TV0", "")
    u = Unit("m", "Main", "Zegar 1 s, potem pompownie PS-01 do PS-08 i sieć między nimi.", tags)
    n = u.net
    n("Zegar T0 chodzi bez przerwy i zaczyna od nowa po 50 s", "T0_MS < 50000 & TON(60s) -> ZEGAR_KONIEC")
    n("Ile ms minęło od poprzedniego skanu; gdy zegar zaczyna od nowa, tyle co ostatnio", "T0_MS > ZEGAR_MS -> SUB(T0_MS, ZEGAR_MS, SKAN_MS)")
    n("Suma ms od ostatniego taktu", "UZBIERANE_MS < 10000 -> MOVE(T0_MS, ZEGAR_MS), ADD(UZBIERANE_MS, SKAN_MS, UZBIERANE_MS)")
    n("TAKT: uzbierała się sekunda, reszta ms przechodzi dalej, więc zegar się nie spóźnia", "UZBIERANE_MS >= 1000 -> SUB(UZBIERANE_MS, 1000, UZBIERANE_MS), TAKT")
    n("Liczba losowa do drgań prądu i ciśnienia", "TAKT -> LIMIT(0, LOS, 65536, LOS), MUL(LOS, 75, LOS), ADD(LOS, 74, LOS), MOD(LOS, 65537, LOS)")
    n("Pierwsze 6 s po starcie bez alarmu sondy", "TON(6s) -> PO_STARCIE")
    return u


def network(doc, tags, prefixes):
    """Each pipe is a row of registers, one for a second of the way: what goes in comes out, only later."""
    stations, plant = doc["stations"], doc["wwtp"]
    names = {s["id"]: f"{s['id']} {s['name']}" for s in stations} | {plant["id"]: plant["name"]}
    tags.add("OCZ_DOPLYW", "MR910", f"{plant['name']}: dopływ, 0.1 l/s")
    tags.add("OCZ_RESZTA", "MR911", f"{plant['name']}: jeszcze nie policzone, 0.1 l")
    tags.add("OCZ_ROB", "MR912", f"{plant['name']}: roboczy")
    tags.add("OCZ_ROBD", "MR914", f"{plant['name']}: roboczy, 32 bity", True)
    tags.add("OCZ_PRZYJETO", "MR916", f"{plant['name']}: przyjęto, 0.1 m3", True)
    for i, s in enumerate(stations, 1):
        p, to = prefixes[s["id"]], s["to"].replace("-", "")
        for second in range(1, s["delayS"] + 1):
            tags.add(f"RURA_{p}_{second}S", f"MR{10 * i + second}", f"Rurociąg {names[s['id']]} → {names[s['to']]}: przepływ sprzed {second} s, 0.1 l/s")
        for pump in (1, 2):
            tags.add(f"{p}_P{pump}_DO_{to}", f"M{10 * i + pump}", f"{names[s['id']]}, pompa P{pump} tłoczy do {names[s['to']]}")
        tags.add(f"{p}_DOPLYWA_DO_{to}", f"M{10 * i + 3}", f"Ścieki z {names[s['id']]} dopływają do {names[s['to']]}")
    chain = ", ".join(f"{s['id']} → {s['to'] if s['to'] != plant['id'] else 'oczyszczalnia'} ({s['delayS']} s)" for s in stations)
    u = Unit("n", "SIEC", f"Kto do kogo tłoczy: {chain}. Załączona pompa po tylu sekundach zwiększa dopływ odbiorcy.", tags)
    n = u.net
    for s in stations:
        p, to, last = prefixes[s["id"]], s["to"].replace("-", ""), s["delayS"]
        way = f"{names[s['id']]} → {names[s['to']]}"
        for pump in (1, 2):
            n(f"{way}: tłoczy pompa P{pump}", f"{p}_P{pump}_PRACA & {p}_P{pump}_PRZEPLYW > 0 -> {p}_P{pump}_DO_{to}")
        shift = [f"MOVE(RURA_{p}_{i - 1}S, RURA_{p}_{i}S)" for i in range(last, 1, -1)]
        n(f"{way}: rurociąg, ścieki płyną {last} s, co sekundę o jedno miejsce dalej", f"TAKT -> {', '.join(shift)}, MOVE({p}_TLOCZENIE, RURA_{p}_1S)")
        n(f"{way}: dopływa do odbiorcy", f"RURA_{p}_{last}S > 0 -> {p}_DOPLYWA_DO_{to}")
    for to in dict.fromkeys(s["to"] for s in stations):
        ends = [f"RURA_{prefixes[s['id']]}_{s['delayS']}S" for s in stations if s["to"] == to]
        goal = "OCZ_DOPLYW" if to == plant["id"] else f"{prefixes[to]}_Z_SIECI"
        senders = " + ".join(s["id"] for s in stations if s["to"] == to)
        boxes = [f"MOVE({ends[0]}, {goal})"] + [f"ADD({goal}, {end}, {goal})" for end in ends[1:]]
        n(f"Dopływ z sieci do {names[to]}: {senders}", "TAKT -> " + ", ".join(boxes))
    n(f"{plant['name']}: przyjęta objętość, 0.1 m3", "TAKT -> ADD(OCZ_RESZTA, OCZ_DOPLYW, OCZ_RESZTA), DIV(OCZ_RESZTA, 1000, OCZ_ROB), W2D(OCZ_ROB, OCZ_ROBD), ADD(OCZ_PRZYJETO, OCZ_ROBD, OCZ_PRZYJETO), MOD(OCZ_RESZTA, 1000, OCZ_RESZTA)")
    return u
