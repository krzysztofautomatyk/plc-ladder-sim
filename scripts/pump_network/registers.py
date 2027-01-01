"""Names of the registers of a pumping station. The offsets come from the contract; here each signal gets its Polish tag."""

WORDS = {  # offset: tag, comment, 32 bits
    0: ("STAN", "Stany, 16 bitów"), 1: ("ALARMY", "Alarmy, 16 bitów"), 2: ("OSTRZEZENIA", "Ostrzeżenia i alarm zbiorczy"),
    3: ("WYJSCIA", "Obraz wyjść: pompy i sygnalizatory"),
    4: ("POZIOM", "Poziom z sondy, mm od dna"), 5: ("DOPLYW_WLASNY", "Dopływ własny zlewni, 0.1 l/s"),
    6: ("DOPLYW_SIEC", "Dopływ z pompowni powyżej, 0.1 l/s"), 7: ("DOPLYW_RAZEM", "Dopływ razem, 0.1 l/s"),
    8: ("TLOCZENIE", "Tłoczenie razem, 0.1 l/s"), 9: ("P1_PRZEPLYW", "P1 tłoczenie, 0.1 l/s"), 10: ("P2_PRZEPLYW", "P2 tłoczenie, 0.1 l/s"),
    11: ("P1_PRAD", "P1 prąd, 0.1 A"), 12: ("P2_PRAD", "P2 prąd, 0.1 A"), 13: ("P1_MOC", "P1 moc, 0.1 kW"), 14: ("P2_MOC", "P2 moc, 0.1 kW"),
    15: ("P1_ZALACZENIA", "P1 liczba załączeń"), 16: ("P2_ZALACZENIA", "P2 liczba załączeń"),
    17: ("PRZELEW_WYPLYW", "Wypływ przelewem, 0.1 l/s"),
    18: ("P1_CZAS", "P1 czas pracy, s", 1), 20: ("P2_CZAS", "P2 czas pracy, s", 1),
    22: ("WYPOMPOWANO", "Wypompowano, 0.1 m3", 1), 24: ("NAPLYNELO", "Napłynęło razem, 0.1 m3", 1), 26: ("PRZELALO", "Wylało się przelewem, 0.1 m3", 1),
    28: ("ZEGAR", "Znak życia, rośnie co 1 s"), 29: ("CISNIENIE", "Ciśnienie w rurociągu tłocznym, 0.01 bar"),
    40: ("PROG_STOP", "Stop pomp, mm od dna"), 41: ("PROG_START", "Start pompy, mm od dna"), 42: ("PROG_DOLACZ", "Dołącz drugą pompę, mm od dna"),
    43: ("PROG_WYSOKI", "Alarm wysokiego poziomu, mm od dna"), 44: ("PROG_PRZELEW", "Krawędź przelewu dla alarmu, mm od dna"),
    45: ("P1_PRAD_NOM", "P1 prąd nominalny, 0.1 A"), 46: ("P1_PRAD_TOL", "P1 dopuszczalna różnica prądu, 0.1 A"),
    47: ("P2_PRAD_NOM", "P2 prąd nominalny, 0.1 A"), 48: ("P2_PRAD_TOL", "P2 dopuszczalna różnica prądu, 0.1 A"),
    49: ("NAST_DOPLYW", "Średni dopływ własny w symulacji, 0.1 l/s"),
    60: ("SREDNICA", "Średnica zbiornika, mm"), 61: ("WYSOKOSC", "Wysokość zbiornika, mm"),
    62: ("WYD_JEDNA", "Wydajność jednej pompy, 0.1 l/s"), 63: ("WYD_DWIE", "Wydajność dwóch pomp razem, 0.1 l/s"), 64: ("MOC_NOM", "Moc jednej pompy, 0.1 kW"),
    70: ("CMD_POTWIERDZ", "Polecenie: potwierdź alarmy (sterownik kasuje)"), 71: ("CMD_KASUJ", "Polecenie: kasuj awarie pomp (sterownik kasuje)"),
    72: ("CMD_REKA", "Tryb: 1 = Ręka, inaczej Auto"), 73: ("CMD_P1_ZAL", "Ręka: 1 = załącz P1"), 74: ("CMD_P2_ZAL", "Ręka: 1 = załącz P2"),
    75: ("CMD_P1_ODSTAW", "1 = P1 odstawiona"), 76: ("CMD_P2_ODSTAW", "1 = P2 odstawiona"), 77: ("CMD_WYCISZ", "1 = dźwięk wyciszony"),
    80: ("SIM_SONDA", "Symulacja: 1 = awaria sondy"), 81: ("SIM_P1_AWARIA", "Symulacja: 1 = awaria silnika P1"), 82: ("SIM_P2_AWARIA", "Symulacja: 1 = awaria silnika P2"),
    83: ("SIM_ZASILANIE", "Symulacja: 1 = brak zasilania"), 84: ("SIM_DESZCZ", "Symulacja: 1 = deszcz, dopływ własny x3"),
    85: ("SIM_P1_ZATOR", "Symulacja: 1 = P1 przytkana"), 86: ("SIM_P2_ZATOR", "Symulacja: 1 = P2 przytkana"),
}
BITS = {  # offset: names of bits 0 to 15
    0: ["AUTO", "SONDA_OK", "TRYB_AWARYJNY", "WEZWANIE", "DOLACZ", "PROWADZI_P2", "PLYWAK_GORA", "PLYWAK_DOL", "SUCHOBIEG", "ZASILANIE_GOTOWE",
        "P1_GOTOWA", "P2_GOTOWA", "", "", "", "SYGNAL_PRZELEWU"],
    1: ["AL_ZASILANIE", "AL_FAZY", "AL_P1", "AL_P2", "AL_P1_SILNIK", "AL_P2_SILNIK", "AL_P1_STYCZNIK", "AL_P2_STYCZNIK", "AL_SONDA", "AL_WYSOKI_POZIOM",
        "AL_SUCHOBIEG", "AL_LIMIT_PRACY", "AL_BRAK_POMP", "", "AL_PRZELEW", "AL_NASTAWY"],
    2: ["OS_P1_PRZYTKANA", "OS_P2_PRZYTKANA", "OS_P1_WILGOC", "OS_P2_WILGOC", "", "", "", "", "", "", "OS_P1_ODSTAWIONA", "OS_P2_ODSTAWIONA",
        "ALARM", "NIEPOTWIERDZONY"],
    3: ["OBRAZ_P1", "OBRAZ_P2", "OBRAZ_SWIATLO", "OBRAZ_DZWIEK"],
}

# What the controller keeps over a restart: latched states and alarms, counters, setpoints, the mode, withdrawal and mute.
# Not kept: one-shot commands, pumps switched on by hand and simulated faults, so that nothing starts by itself.
KEPT = {0, 1, 2, 15, 16, *range(18, 28), *range(40, 50), 72, 75, 76, 77}
# In MR: volume, what arrives next from the network, place in the wave, time on floats, remainders of the counters
KEPT_MR = {0, 1, 5, 6, 12, 17, 18, 19}


def check(signals):
    """Every signal of the contract has its register here, and the other way round."""
    offsets = {s["offset"] for s in signals}
    if offsets != set(WORDS):
        raise ValueError(f"offsets that differ from the contract: {sorted(offsets ^ set(WORDS))}")
    bits = {(s["offset"], s["bit"]) for s in signals if "bit" in s}
    if bits != {(o, i) for o, names in BITS.items() for i, name in enumerate(names) if name}:
        raise ValueError("bits that differ from the contract")
    for s in signals:
        if (s["type"] == "uint32") != (len(WORDS[s["offset"]]) == 3):
            raise ValueError(f"size of {s['name']}")


def ranges(numbers):
    """Registers as [first, how many]."""
    found = []
    for n in sorted(numbers):
        if found and sum(found[-1]) == n:
            found[-1][1] += 1
        else:
            found.append([n, 1])
    return found


def writable(signals):
    return {s["offset"] for s in signals if s["access"] == "read_write"}


def add_tags(tags, prefix, base, station, signals):
    """Tags of one station: registers of the contract, the simulated panel and the working memory."""
    named = {}
    for s in signals:
        if "bit" not in s:
            named.setdefault(s["offset"], s["name"])
    where = f"{station['id']} {station['name']}"
    for offset, (name, comment, *double) in WORDS.items():
        signal = f" [{named[offset]}]" if offset in named else ""
        tags.add(f"{prefix}_{name}", f"R{base + offset}", f"{where}: {comment}{signal}", bool(double))
    for offset, names in BITS.items():
        for bit, name in enumerate(names):
            if name:
                tags.bit(f"{prefix}_{name}", base + offset, bit)
    place = base // 10
    for i, (name, comment) in enumerate([("P1_PRACA", "Stycznik pompy P1"), ("P2_PRACA", "Stycznik pompy P2"),
                                         ("SWIATLO", "Sygnalizator świetlny"), ("DZWIEK", "Sygnalizator dźwiękowy")]):
        tags.add(f"{prefix}_{name}", f"Q{place + i}", f"{where}: {comment}")
    for i, (name, comment) in enumerate([("WE_ZANIK_FAZY", "Przekaźnik faz zgłasza zanik"), ("WE_P1_STYCZNIK_ZLY", "Stycznik P1 nie potwierdza"),
                                         ("WE_P2_STYCZNIK_ZLY", "Stycznik P2 nie potwierdza"), ("WE_P1_WILGOC", "Wilgoć w pompie P1"),
                                         ("WE_P2_WILGOC", "Wilgoć w pompie P2")]):
        tags.add(f"{prefix}_{name}", f"I{place + i}", f"{where}: {comment} (1 = usterka, przełącz w tym oknie)")
    for i, name in enumerate("PAMIEC_PUSTA PROGI_OK P1_NASTAWY_OK P2_NASTAWY_OK SONDA_STERUJE ZASILANIE_JEST P1_SILNIK_OK P2_SILNIK_OK "
                             "P1_POTWIERDZENIE P2_POTWIERDZENIE KASOWANIE ZMIANA_POMPY P1_CHCE P2_CHCE BLOK_P1 BLOK_P2 LICZ_LIMIT".split()):
        tags.add(f"{prefix}_{name}", f"M{base + i}", f"{where}: wewnętrzny")
    for i, name, comment, double in [
        (0, "OBJETOSC", "Ścieki w zbiorniku, 0.1 l", True), (2, "ROBD", "Roboczy, 32 bity", True),
        (4, "POZIOM_RZECZ", "Poziom w zbiorniku, mm", False), (5, "Z_SIECI", "Dopływa z sieci w tej sekundzie, 0.1 l/s", False),
        (6, "FALA", "Miejsce w fali dopływu, s", False), (7, "PROCENT", "Dopływ własny w % średniego", False),
        (8, "ROB1", "Roboczy", False), (9, "DOSTEPNE", "Ile da się wypompować w tej sekundzie, 0.1 l", False),
        (10, "P1_OBC", "P1 obciążenie, %", False), (11, "P2_OBC", "P2 obciążenie, %", False),
        (12, "LIMIT_SEK", "Praca z pływaków bez górnego, s", False), (13, "P1_GORA", "P1 najwyższy dobry prąd, 0.1 A", False),
        (14, "P1_SUMA", "P1 prąd z tolerancją, 0.1 A", False), (15, "P2_GORA", "P2 najwyższy dobry prąd, 0.1 A", False),
        (16, "P2_SUMA", "P2 prąd z tolerancją, 0.1 A", False), (17, "RESZTA_TLOCZENIE", "Jeszcze nie policzone, 0.1 l", False),
        (18, "RESZTA_DOPLYW", "Jeszcze nie policzone, 0.1 l", False), (19, "RESZTA_PRZELEW", "Jeszcze nie policzone, 0.1 l", False),
    ]:
        tags.add(f"{prefix}_{name}", f"MR{base + i}", f"{where}: {comment}", double)
