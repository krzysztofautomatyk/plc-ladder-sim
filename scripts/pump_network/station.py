"""The program of one pumping station: its tank and pumps as the plant, then the control of them."""

import math

from ladder import Unit

# What the contract leaves open, per station: seconds of a wave of the inflow, and where it begins; the level at the start, mm
WAVES = {"PS-01": (420, 30, 900), "PS-02": (510, 200, 700), "PS-03": (620, 410, 1150), "PS-04": (370, 100, 750),
         "PS-05": (740, 500, 1000), "PS-06": (460, 330, 1100), "PS-07": (560, 20, 800), "PS-08": (880, 640, 1500)}
CLOG_FLOW, CLOG_LOAD = 45, 40  # a clogged pump: % of the flow, and how many % more current
TOLERANCE = 25  # % of the nominal current
RUN_LIMIT = 3600  # s of work on floats alone


def geometry(s):
    """Tenths of a litre: for a metre of depth, up to the overflow, and in the full tank."""
    metre = round(math.pi * (s["diameterMm"] / 1000) ** 2 / 4 * 10000)
    return metre, -(-metre * s["overflowMm"] // 1000), metre * s["heightMm"] // 1000


def seeds(s, base):
    _, start, level = WAVES[s["id"]]
    volume = geometry(s)[0] * level // 1000
    return [dict(area="memory_word", index=base + i, value=v) for i, v in ((0, volume >> 16), (1, volume & 0xFFFF), (6, start))]


def station(s, number, to, tags, prefix):
    place = f"{s['id']} {s['name']}"
    about = (f"Pompownia {place}: zbiornik {s['diameterMm']} x {s['heightMm']} mm, dwie pompy po {s['powerNom'] / 10:g} kW, "
             f"tłoczy do {to} po {s['delayS']} s. Nastawy i polecenia: R{100 * number + 40} do R{100 * number + 86}.")
    u = Unit(f"s{number}", f"{prefix}_{s['name']}", about, tags, f"{prefix}_", 25 * (number - 1) + 10)
    plant(u, s, number, about)
    sensors(u, s)
    control(u)
    alarms(u)
    return u


def plant(u, s, k, about):
    n = u.net
    metre, to_overflow, full = geometry(s)
    q1, q2, amps, kw = s["pumpFlowOne"], s["pumpFlowBoth"], s["currentNom"], s["powerNom"]
    wave = WAVES[s["id"]][0]
    n(f"{about} Dane konstrukcyjne dla SCADA", f"TRUE -> MOVE({s['diameterMm']}, SREDNICA), MOVE({s['heightMm']}, WYSOKOSC), MOVE({q1}, WYD_JEDNA), MOVE({q2}, WYD_DWIE), MOVE({kw}, MOC_NOM)")
    n("Skasowana pamięć: wszystkie progi równe 0", "PROG_STOP == 0 & PROG_START == 0 & PROG_DOLACZ == 0 & PROG_WYSOKI == 0 & PROG_PRZELEW == 0 -> PAMIEC_PUSTA")
    n("Skasowana pamięć: progi fabryczne, mm od dna", "PAMIEC_PUSTA -> " + ", ".join(f"MOVE({s[key]}, {tag})" for key, tag in (("stopMm", "PROG_STOP"), ("startMm", "PROG_START"), ("joinMm", "PROG_DOLACZ"), ("highMm", "PROG_WYSOKI"), ("overflowMm", "PROG_PRZELEW"))))
    tol = round(amps * TOLERANCE / 100)
    n("Skasowana pamięć: prądy i dopływ fabryczne", f"PAMIEC_PUSTA -> MOVE({amps}, P1_PRAD_NOM), MOVE({tol}, P1_PRAD_TOL), MOVE({amps}, P2_PRAD_NOM), MOVE({tol}, P2_PRAD_TOL), MOVE({s['ownInflow']}, NAST_DOPLYW)")

    n("OBIEKT: dopływ własny faluje wokół nastawy, licznik sekund fali", "TAKT -> ADD(FALA, 1, FALA)")
    n(f"Koniec fali po {wave} s", f"FALA >= {wave} -> MOVE(0, FALA)")
    n("Fala rośnie od 75 do 125 % nastawy", f"FALA < {wave // 2} -> MUL(FALA, 50, ROB1), DIV(ROB1, {wave // 2}, ROB1), ADD(ROB1, 75, PROCENT)")
    n("Fala opada od 125 do 75 % nastawy", f"FALA >= {wave // 2} -> SUB(FALA, {wave // 2}, ROB1), MUL(ROB1, 50, ROB1), DIV(ROB1, {wave - wave // 2}, ROB1), SUB(125, ROB1, PROCENT)")
    n("Dopływ własny; nastawa ponad 50 l/s liczy się jak 50 l/s", "TAKT -> MIN(NAST_DOPLYW, 500, ROB1), MUL(ROB1, PROCENT, ROB1), ADD(ROB1, 50, ROB1), DIV(ROB1, 100, DOPLYW_WLASNY)")
    n("Deszcz: dopływ własny trzy razy większy", "TAKT & SIM_DESZCZ == 1 -> MUL(DOPLYW_WLASNY, 3, DOPLYW_WLASNY)")
    n("Dopływ razem: własny i to, co dotarło z pompowni powyżej (liczy program SIEC)", "TAKT -> MIN(Z_SIECI, 10000, DOPLYW_SIEC), ADD(DOPLYW_WLASNY, DOPLYW_SIEC, DOPLYW_RAZEM)")
    for p, o in ((1, 2), (2, 1)):
        n(f"P{p} stoi: nie tłoczy", f"TAKT & !P{p}_PRACA -> MOVE(0, P{p}_PRZEPLYW)")
        n(f"P{p} sama: {q1 / 10:g} l/s", f"TAKT & P{p}_PRACA & !P{o}_PRACA -> MOVE({q1}, P{p}_PRZEPLYW)")
        n(f"P{p} razem z P{o}: połowa z {q2 / 10:g} l/s", f"TAKT & P{p}_PRACA & P{o}_PRACA -> MOVE({q2 // 2}, P{p}_PRZEPLYW)")
        n(f"P{p} przytkana: zostaje {CLOG_FLOW} % wydajności", f"TAKT & SIM_P{p}_ZATOR == 1 -> MUL(P{p}_PRZEPLYW, {CLOG_FLOW}, ROB1), DIV(ROB1, 100, P{p}_PRZEPLYW)")
    n("Objętość zawsze od 0 do pełnego zbiornika, 0.1 l", f"TRUE -> LIMIT(0, OBJETOSC, {full}, OBJETOSC)")
    n("Bilans, co 1 s: dopływ wpada do zbiornika (0.1 l/s przez 1 s to 0.1 l)", "TAKT -> W2D(DOPLYW_RAZEM, ROBD), ADD(OBJETOSC, ROBD, OBJETOSC)")
    n("Pompy nie wypompują więcej, niż jest", "TAKT -> MIN(OBJETOSC, 30000, ROBD), D2W(ROBD, DOSTEPNE), MIN(P1_PRZEPLYW, DOSTEPNE, P1_PRZEPLYW), SUB(DOSTEPNE, P1_PRZEPLYW, DOSTEPNE), MIN(P2_PRZEPLYW, DOSTEPNE, P2_PRZEPLYW)")
    n("Bilans: tłoczenie ubywa ze zbiornika", "TAKT -> ADD(P1_PRZEPLYW, P2_PRZEPLYW, TLOCZENIE), W2D(TLOCZENIE, ROBD), SUB(OBJETOSC, ROBD, OBJETOSC)")
    n("Poniżej przelewu nic nie wypływa", "TAKT -> MOVE(0, PRZELEW_WYPLYW)")
    n(f"Bilans: ponad {s['overflowMm']} mm wypływa przelewem ćwierć nadmiaru na sekundę", f"TAKT & OBJETOSC > {to_overflow} -> SUB(OBJETOSC, {to_overflow}, ROBD), DIV(ROBD, 4, ROBD), SUB(OBJETOSC, ROBD, OBJETOSC), D2W(ROBD, PRZELEW_WYPLYW)")
    n("Bilans: z pełnego zbiornika wypływa wszystko, co się nie mieści", f"TAKT & OBJETOSC > {full} -> SUB(OBJETOSC, {full}, ROBD), D2W(ROBD, ROB1), ADD(PRZELEW_WYPLYW, ROB1, PRZELEW_WYPLYW), MOVE({full}, OBJETOSC)")
    n(f"Poziom z objętości: 1 m to {metre / 10:g} l", f"TRUE -> MUL(OBJETOSC, 1000, ROBD), DIV(ROBD, {metre}, ROBD), D2W(ROBD, POZIOM_RZECZ)")
    for what, flow, rest, total in (("Napłynęło", "DOPLYW_RAZEM", "RESZTA_DOPLYW", "NAPLYNELO"), ("Wypompowano", "TLOCZENIE", "RESZTA_TLOCZENIE", "WYPOMPOWANO"), ("Wylało się", "PRZELEW_WYPLYW", "RESZTA_PRZELEW", "PRZELALO")):
        n(f"{what}, 0.1 m3; reszta czeka na następną sekundę", f"TAKT -> ADD({rest}, {flow}, {rest}), DIV({rest}, 1000, ROB1), W2D(ROB1, ROBD), ADD({total}, ROBD, {total}), MOD({rest}, 1000, {rest})")
    for p, spread in ((1, 3 * k + 1), (2, 5 * k + 2)):
        n(f"P{p} obciążenie: 97 do 103 %", f"TAKT -> DIV(LOS, {spread}, ROBD), MOD(ROBD, 7, ROBD), D2W(ROBD, ROB1), ADD(ROB1, 97, P{p}_OBC)")
        n(f"P{p} przytkana: pobiera o {CLOG_LOAD} % więcej", f"TAKT & SIM_P{p}_ZATOR == 1 -> ADD(P{p}_OBC, {CLOG_LOAD}, P{p}_OBC)")
        n(f"P{p} prąd, 0.1 A", f"TAKT & P{p}_PRACA -> MUL({amps}, P{p}_OBC, ROB1), ADD(ROB1, 50, ROB1), DIV(ROB1, 100, P{p}_PRAD)")
        n(f"P{p} moc, 0.1 kW", f"TAKT & P{p}_PRACA -> MUL({kw}, P{p}_OBC, ROB1), ADD(ROB1, 50, ROB1), DIV(ROB1, 100, P{p}_MOC)")
        n(f"P{p} stoi: bez prądu", f"!P{p}_PRACA -> MOVE(0, P{p}_PRAD), MOVE(0, P{p}_MOC)")
        n(f"P{p} czas pracy, s", f"TAKT & P{p}_PRACA -> ADD(P{p}_CZAS, 1, P{p}_CZAS)")
    n("Ciśnienie: słup cieczy i opory rosnące z przepływem, 0.01 bar", f"TAKT -> MUL(TLOCZENIE, 80, ROB1), DIV(ROB1, {q2}, ROB1), ADD(ROB1, {s['heightMm'] // 40}, CISNIENIE), MOD(LOS, 4, ROBD), D2W(ROBD, ROB1), ADD(CISNIENIE, ROB1, CISNIENIE)")


def sensors(u, s):
    n = u.net
    n("CZUJNIKI: znak życia dla SCADA, od początku po 65535", "ZEGAR >= 65535 & TAKT -> MOVE(0, ZEGAR)")
    n("Znak życia, co 1 s", "ZEGAR < 65535 & TAKT -> ADD(ZEGAR, 1, ZEGAR)")
    n(f"Pływak górny podniesiony od {s['highMm']} mm", f"POZIOM_RZECZ >= {s['highMm']} -> S(PLYWAK_GORA)")
    n("Pływak górny opada 8 cm niżej", f"POZIOM_RZECZ <= {s['highMm'] - 80} -> R(PLYWAK_GORA)")
    n(f"Pływak dolny zanurzony od {s['stopMm'] - 170} mm", f"POZIOM_RZECZ >= {s['stopMm'] - 170} -> S(PLYWAK_DOL)")
    n("Pływak dolny wynurza się 8 cm niżej", f"POZIOM_RZECZ <= {s['stopMm'] - 250} -> R(PLYWAK_DOL)")
    n("Sonda sprawna po 5 s dobrego sygnału, awaria po 1 s złego", "SIM_SONDA != 1 & TON(5s) & TOF(1s) -> SONDA_OK")
    n("Poziom z sondy; po awarii zostaje ostatni", "SIM_SONDA != 1 -> MOVE(POZIOM_RZECZ, POZIOM)")
    n("Zasilanie obecne", "SIM_ZASILANIE != 1 -> ZASILANIE_JEST")
    n("Pompy ruszają 5 s po powrocie zasilania i faz", "ZASILANIE_JEST & !WE_ZANIK_FAZY & TON(5s) -> ZASILANIE_GOTOWE")
    for p in (1, 2):
        n(f"P{p}: silnik bez awarii", f"SIM_P{p}_AWARIA != 1 -> P{p}_SILNIK_OK")
        n(f"P{p}: stycznik potwierdza pracę", f"P{p}_PRACA & !WE_P{p}_STYCZNIK_ZLY -> P{p}_POTWIERDZENIE")
    n("Suchobieg: dolny pływak wynurzony", "!PLYWAK_DOL & TON(500ms) -> SUCHOBIEG")
    n("Sygnał przelewu: górny pływak podniesiony przez 1 s", "PLYWAK_GORA & TON(1s) -> SYGNAL_PRZELEWU")


def control(u):
    n = u.net
    n("NASTAWY: progi w dobrej kolejności, 0 < stop < start < dołącz < wysoki < przelew < wysokość", "PROG_STOP > 0 & PROG_STOP < PROG_START & PROG_START < PROG_DOLACZ & PROG_DOLACZ < PROG_WYSOKI & PROG_WYSOKI < PROG_PRZELEW & PROG_PRZELEW < WYSOKOSC -> PROGI_OK")
    for p in (1, 2):
        n(f"P{p}: nastawy prądu w zakresie", f"P{p}_PRAD_NOM >= 1 & P{p}_PRAD_NOM <= 1000 & P{p}_PRAD_TOL >= 1 & P{p}_PRAD_TOL <= 500 -> P{p}_NASTAWY_OK")
    n("STEROWANIE: tryb Auto, gdy nie wybrano Ręki", "CMD_REKA != 1 -> AUTO")
    n("Kasowanie awarii", "CMD_KASUJ == 1 -> KASOWANIE")
    n("Sonda steruje tylko z dobrymi progami", "SONDA_OK & PROGI_OK -> SONDA_STERUJE")
    n("Tryb awaryjny: w Auto bez sondy sterują pływaki", "AUTO & !SONDA_STERUJE -> TRYB_AWARYJNY")
    n("Stop z sondy", "SONDA_STERUJE & POZIOM <= PROG_STOP -> R(WEZWANIE), R(DOLACZ)")
    n("Start z sondy", "SONDA_STERUJE & POZIOM >= PROG_START -> S(WEZWANIE)")
    n("Druga pompa dołącza, gdy jedna nie nadąża", "SONDA_STERUJE & POZIOM >= PROG_DOLACZ -> S(WEZWANIE), S(DOLACZ)")
    n("Bez sondy wyłącza dolny pływak", "!SONDA_STERUJE & SUCHOBIEG -> R(WEZWANIE), R(DOLACZ)")
    n("Górny pływak załącza obie pompy", "SYGNAL_PRZELEWU -> S(WEZWANIE), S(DOLACZ)")
    n("Limit pracy z pływaków: kiedy liczyć", "!SONDA_STERUJE & !SYGNAL_PRZELEWU & WEZWANIE & AUTO -> LICZ_LIMIT")
    n("Limit pracy: od nowa", "!LICZ_LIMIT -> MOVE(0, LIMIT_SEK)")
    n("Limit pracy: licznik sekund", "LICZ_LIMIT & TAKT -> ADD(LIMIT_SEK, 1, LIMIT_SEK)")
    n(f"Limit {RUN_LIMIT // 60} min przekroczony, pompy stop: sprawdź dolny pływak", f"LICZ_LIMIT & LIMIT_SEK >= {RUN_LIMIT} -> S(AL_LIMIT_PRACY), R(WEZWANIE), R(DOLACZ)")
    n("Koniec alarmu limitu pracy", "(SONDA_STERUJE | SUCHOBIEG | KASOWANIE) -> R(AL_LIMIT_PRACY)")
    n("W trybie Ręka nie ma wezwania", "!AUTO -> R(WEZWANIE), R(DOLACZ)")
    n("Zmiana pompy prowadzącej po każdym cyklu: po P1 będzie P2", "N(WEZWANIE) & !PROWADZI_P2 -> S(ZMIANA_POMPY)")
    n("Zmiana pompy prowadzącej: po P2 będzie P1", "N(WEZWANIE) & PROWADZI_P2 -> R(PROWADZI_P2)")
    n("Zmiana pompy prowadzącej: teraz P2", "ZMIANA_POMPY -> S(PROWADZI_P2), R(ZMIANA_POMPY)")
    for p in (1, 2):
        n(f"P{p}: awaria silnika, z pamięcią", f"!P{p}_SILNIK_OK -> S(AL_P{p}_SILNIK)")
        n(f"P{p}: kasowanie awarii silnika, gdy minęła", f"KASOWANIE & P{p}_SILNIK_OK -> R(AL_P{p}_SILNIK)")
        n(f"P{p}: kasowanie awarii stycznika", f"KASOWANIE -> R(AL_P{p}_STYCZNIK)")
        n(f"P{p}: stycznik nie potwierdził w 3 s, z pamięcią", f"P{p}_PRACA & !P{p}_POTWIERDZENIE & TON(3s) -> S(AL_P{p}_STYCZNIK)")
        n(f"P{p}: awaria zbiorcza", f"(AL_P{p}_SILNIK | AL_P{p}_STYCZNIK) -> AL_P{p}")
        n(f"P{p}: gotowa do pracy", f"ZASILANIE_GOTOWE & !SUCHOBIEG & !AL_P{p} & CMD_P{p}_ODSTAW != 1 -> P{p}_GOTOWA")
        n(f"P{p}: załączenie ręczne nie czeka na powrót gotowości ani trybu Ręka", f"(AUTO | !P{p}_GOTOWA) -> MOVE(0, CMD_P{p}_ZAL)")
    n("Rezerwa przejmuje prowadzenie: P2 za P1", "WEZWANIE & !PROWADZI_P2 & !P1_GOTOWA & P2_GOTOWA -> S(PROWADZI_P2)")
    n("Rezerwa przejmuje prowadzenie: P1 za P2", "WEZWANIE & PROWADZI_P2 & !P2_GOTOWA & P1_GOTOWA -> R(PROWADZI_P2)")
    for p, o, leads in ((1, 2, "!PROWADZI_P2"), (2, 1, "PROWADZI_P2")):
        n(f"P{p}: prowadzi, jest dołączona, zastępuje P{o} albo Ręka", f"(AUTO & WEZWANIE & {leads} | AUTO & WEZWANIE & DOLACZ | AUTO & WEZWANIE & !P{o}_GOTOWA | !AUTO & CMD_P{p}_ZAL == 1) -> P{p}_CHCE")
        n(f"P{p}: stycznik", f"P{p}_CHCE & P{p}_GOTOWA & (P{p}_PRACA | !BLOK_P{p} | !P{o}_PRACA) -> P{p}_PRACA")
        n(f"P{o} dołącza najwcześniej 5 s po starcie P{p}", f"P(P{p}_PRACA) & TOF(5s) -> BLOK_P{o}")
        n(f"P{p}: licznik załączeń od początku", f"P{p}_ZALACZENIA >= 65535 -> MOVE(0, P{p}_ZALACZENIA)")
        n(f"P{p}: liczba załączeń", f"P(P{p}_PRACA) -> ADD(P{p}_ZALACZENIA, 1, P{p}_ZALACZENIA)")


ALARMS = "AL_ZASILANIE AL_FAZY AL_P1 AL_P2 AL_SONDA AL_WYSOKI_POZIOM AL_SUCHOBIEG AL_LIMIT_PRACY AL_BRAK_POMP AL_PRZELEW AL_NASTAWY".split()


def alarms(u):
    n = u.net
    for p in (1, 2):
        n(f"OSTRZEŻENIA: P{p} granice prądu", f"P{p}_NASTAWY_OK -> ADD(P{p}_PRAD_NOM, P{p}_PRAD_TOL, P{p}_GORA), ADD(P{p}_PRAD, P{p}_PRAD_TOL, P{p}_SUMA)")
        n(f"P{p}: prąd poza tolerancją przez 2 s, pompa przytkana", f"P{p}_NASTAWY_OK & P{p}_PRACA & P{p}_PRAD > 0 & (P{p}_PRAD > P{p}_GORA | P{p}_SUMA < P{p}_PRAD_NOM) & TON(2s) -> OS_P{p}_PRZYTKANA")
        n(f"P{p}: wilgoć w pompie", f"WE_P{p}_WILGOC -> OS_P{p}_WILGOC")
        n(f"P{p}: odstawiona", f"CMD_P{p}_ODSTAW == 1 -> OS_P{p}_ODSTAWIONA")
    n("ALARMY: brak zasilania", "!ZASILANIE_JEST -> AL_ZASILANIE")
    n("Zanik fazy", "WE_ZANIK_FAZY -> AL_FAZY")
    n("Awaria sondy; pierwsze 6 s po starcie bez alarmu", "!SONDA_OK & PO_STARCIE -> AL_SONDA")
    n("Złe nastawy: progi, prądy albo dopływ", "(!PROGI_OK | !P1_NASTAWY_OK | !P2_NASTAWY_OK | NAST_DOPLYW > 500) -> AL_NASTAWY")
    n("Wysoki poziom z sondy albo z pływaka; w trybie awaryjnym pływak to zwykły start", "(SONDA_STERUJE & POZIOM >= PROG_WYSOKI | SYGNAL_PRZELEWU & !TRYB_AWARYJNY | SYGNAL_PRZELEWU & !P1_PRACA & !P2_PRACA) -> AL_WYSOKI_POZIOM")
    n("Suchobieg; w trybie awaryjnym to zwykły stop", "SUCHOBIEG & !TRYB_AWARYJNY -> AL_SUCHOBIEG")
    n("Żadna pompa nie ruszyła przez 90 s", "WEZWANIE & !P1_PRACA & !P2_PRACA & TON(90s) -> AL_BRAK_POMP")
    n("Ścieki wypływają przelewem", "(SONDA_STERUJE & POZIOM >= PROG_PRZELEW | PRZELEW_WYPLYW > 0) -> AL_PRZELEW")
    n("Alarm zbiorczy i światło", "(" + " | ".join(ALARMS) + ") -> ALARM, SWIATLO, OBRAZ_SWIATLO")
    n("Każdy nowy alarm czeka na potwierdzenie", "(" + " | ".join(f"P({a})" for a in ALARMS) + ") -> S(NIEPOTWIERDZONY)")
    n("Potwierdzenie, kasowanie albo koniec alarmów", "(KASOWANIE | CMD_POTWIERDZ == 1 | !ALARM) -> R(NIEPOTWIERDZONY)")
    n("Dźwięk do potwierdzenia albo wyciszenia", "NIEPOTWIERDZONY & CMD_WYCISZ != 1 -> DZWIEK, OBRAZ_DZWIEK")
    n("Obraz pracy P1 dla SCADA", "P1_PRACA -> OBRAZ_P1")
    n("Obraz pracy P2 dla SCADA", "P2_PRACA -> OBRAZ_P2")
    n("Polecenia jednorazowe wykonane", "TRUE -> MOVE(0, CMD_POTWIERDZ), MOVE(0, CMD_KASUJ)")
