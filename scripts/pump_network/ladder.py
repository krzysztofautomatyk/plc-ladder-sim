"""Ladder networks from lines of text, and the tags that the lines name.

`A & !B & (C | D) & LEVEL >= 1200 & TON(5s) -> COIL, S(LATCH), R(LATCH), ADD(X, 1, X)`: the notation of the application
(src-tauri/src/plc/notation) without numbers of timers and with the names of bits inside registers. The number type of a
box follows from its tags. `W2D` and `D2W` turn a word into a 32-bit number and back.
"""

import re

AREAS = {"I": "discrete", "Q": "coil", "M": "memory_bit", "R": "holding", "MR": "memory_word", "IW": "input_reg", "TV": "timer"}
COMPARE = {"==": "eq", "!=": "ne", ">": "gt", ">=": "ge", "<": "lt", "<=": "le"}
MATH = {"ADD", "SUB", "MUL", "DIV", "MOD", "MIN", "MAX"}
TOKEN = re.compile(r"\s*(->|==|!=|>=|<=|[!&|(),<>]|\d+(?:ms|s)\b|\d+|[A-Z][A-Z0-9_]*)")


class Tags:
    """Names of addresses. `bit` names live only in the labels of the elements: the application has no tags for them."""

    def __init__(self):
        self.symbols, self.known = [], {}

    def add(self, name, address, comment, double=False):
        area, index = re.fullmatch(r"([A-Z]+)(\d+)", address).groups()
        index = int(index)
        if name in self.known:
            raise ValueError(f"tag {name} twice")
        if area == "TV":  # elapsed time of a timer, see TIMER_HR_BASE
            self.known[name] = ({"area": "holding", "index": 2048 + 2 * index}, False, False)
            return
        for other, (place, _, two) in self.known.items():
            overlap = place["area"] == AREAS[area] and "bit" not in place and abs(place["index"] - index) < 1 + (two or double)
            if overlap and (place["index"] == index or (two if place["index"] < index else double)):
                raise ValueError(f"{name} and {other} share {address}")
        kind = "bool" if area in "IQM" else "d_int" if double else "word"
        self.symbols.append(dict(id=f"t_{name.lower()}", name=name, area=AREAS[area], index=index, data_type=kind,
                                 comment=comment, address_display=address))
        self.known[name] = ({"area": AREAS[area], "index": index}, kind == "bool", double)

    def bit(self, name, register, bit):
        if name in self.known:
            raise ValueError(f"bit {name} twice")
        self.known[name] = ({"area": "holding", "index": register, "bit": bit}, True, False)


class Unit:
    """One program of the project. `own` is the prefix of its tags, which the lines leave out."""

    def __init__(self, key, name, description, tags, own="", first_timer=0):
        self.key, self.name, self.description = key, name, description
        self.tags, self.own, self.timer = tags, own, first_timer
        self.rungs, self.labels = [], {}

    # ── names ────────────────────────────────────────────────────────────────
    def _find(self, name):
        for full in (f"{self.own}{name}", name):
            if full in self.tags.known:
                return full, self.tags.known[full]
        raise KeyError(f"{self.name}: no tag {name}")

    def _short(self, name):
        """The diagram has room for about ten characters, so the name of the station goes, except between stations."""
        if self.own:
            return name.removeprefix(self.own)
        for pattern, shorter in ((r"RURA_(PS\d+)_(\d+)S", r"\1 \2 s"), (r"PS\d+_(P\d)_DO_(\w+)", r"\1→\2"), (r"PS\d+_DOPLYWA_DO_(\w+)", r"→\1"),
                                 (r"(PS\d+)_(P\d)_\w+", r"\1 \2"), (r"(PS\d+)_Z_SIECI", r"→\1")):
            if re.fullmatch(pattern, name):
                return re.sub(pattern, shorter, name)
        return name

    def _bit(self, name):
        full, (place, is_bit, _) = self._find(name)
        if not is_bit:
            raise TypeError(f"{name} is not a bit")
        self.labels[self._id()] = self._short(full)
        return dict(place)

    def _words(self, *names):
        """Operands and whether any of them is a 32-bit number."""
        found = [None if n.isdigit() else self._find(n)[1] for n in names]
        if any(f and f[1] for f in found):
            raise TypeError(f"a bit among {names}")
        double = any(f and f[2] for f in found)
        places = []
        for name, f in zip(names, found):
            if f is None:
                value = int(name)
                place = {"area": "constant", "index": value & 0xFFFF}
                if double:
                    place["high"] = value >> 16
                elif value > 0xFFFF:
                    raise ValueError(f"{value} does not fit a word")
            elif double and not f[2]:
                raise TypeError(f"{name} is a word beside a 32-bit number in {names}")
            else:
                place = dict(f[0])
            places.append(place)
        return places, {"data_type": "d_int"} if double else {}

    def _label(self, name):
        if not name.isdigit():
            self.labels[self._id()] = self._short(self._find(name)[0])

    def _id(self):
        return f"{self.key}n{len(self.rungs) + 1}e{self.count}"

    def _element(self, kind, **fields):
        made = {"type": kind, "id": self._id(), **fields}
        self.count += 1
        return made

    # ── text ─────────────────────────────────────────────────────────────────
    def net(self, comment, text):
        self.count, self.tokens, self.at = 1, [], 0
        text = text.strip()
        while self.at < len(text):
            found = TOKEN.match(text, self.at)
            if not found:
                raise SyntaxError(f"{self.name}: {text[self.at:]}")
            self.tokens.append(found[1])
            self.at = found.end()
        elements = [] if self._take("TRUE") else self._series(True)
        self._need("->")
        coils = False
        while True:
            made = self._output()
            if coils and not made["type"].startswith("coil"):
                raise SyntaxError(f"{self.name}: a box behind a coil in {text}")
            coils = made["type"].startswith("coil")
            elements.append(made)
            if not self._take(","):
                break
        if self.tokens:
            raise SyntaxError(f"{self.name}: {self.tokens} left in {text}")
        self.rungs.append(dict(id=f"{self.key}n{len(self.rungs) + 1}", comment=comment, elements=elements, or_branches=[], enabled=True))

    def _take(self, token):
        if self.tokens and self.tokens[0] == token:
            return self.tokens.pop(0)
        return None

    def _need(self, token):
        if not self._take(token):
            raise SyntaxError(f"{self.name}: {token} expected before {self.tokens[:4]}")

    def _arguments(self):
        self._need("(")
        found = [self.tokens.pop(0)]
        while self._take(","):
            found.append(self.tokens.pop(0))
        self._need(")")
        return found

    def _series(self, groups):
        found = [self._condition(groups)]
        while self._take("&"):
            found.append(self._condition(groups))
        return found

    def _condition(self, groups):
        if self.tokens[0] == "(":
            if not groups:
                raise SyntaxError("a group inside a group")
            self.tokens.pop(0)
            key = self._id()
            self.count += 1
            branches = [self._series(False)]
            while self._take("|"):
                branches.append(self._series(False))
            self._need(")")
            return {"type": "parallel", "id": key, "branches": branches}
        if self._take("!"):
            return self._element("contact_nc", address=self._bit(self.tokens.pop(0)))
        name = self.tokens.pop(0)
        if name in ("P", "N"):
            (bit,) = self._arguments()
            return self._element("contact_rising" if name == "P" else "contact_falling", address=self._bit(bit))
        if name in ("TON", "TOF"):
            (time,) = self._arguments()
            ms = int(time[:-2]) if time.endswith("ms") else 1000 * int(time[:-1])
            self.timer += 1
            return self._element(name.lower(), preset_ms=ms, timer_index=self.timer - 1, done_address=None)
        if self.tokens[0] in COMPARE:
            op = COMPARE[self.tokens.pop(0)]
            (a, b), kind = self._words(name, self.tokens.pop(0))
            self._label(name)
            return self._element("compare", op=op, a=a, b=b, **kind)
        return self._element("contact_no", address=self._bit(name))

    def _output(self):
        name = self.tokens.pop(0)
        if self.tokens[:1] != ["("]:
            return self._element("coil", address=self._bit(name))
        args = self._arguments()
        if name in ("S", "R"):
            (bit,) = args
            return self._element("coil_set" if name == "S" else "coil_reset", address=self._bit(bit))
        if name in ("W2D", "D2W"):
            (source, dest), ends = args, ("word", "d_int")
            if name == "D2W":
                ends = ends[::-1]
            (a,), (b,) = self._words(source)[0], self._words(dest)[0]
            if [self._find(n)[1][2] for n in args] != [e == "d_int" for e in ends]:
                raise TypeError(f"{name}{args}")
            self._label(dest)
            return self._element("convert", **{"from": ends[0], "to": ends[1]}, source=a, dest=b)
        places, kind = self._words(*args)
        self._label(args[-1])
        if name == "MOVE":
            return self._element("move", source=places[0], dest=places[1], **kind)
        if name == "LIMIT":
            return self._element("function", op="limit", a=places[0], b=places[1], c=places[2], dest=places[3], **kind)
        if name not in MATH:
            raise SyntaxError(f"no box {name}")
        a, b, dest = places
        return self._element("math", op=name.lower(), a=a, b=b, dest=dest, **kind)

    # ── project ──────────────────────────────────────────────────────────────
    def as_json(self, calls=(), main=False):
        program = dict(name=self.name, version="1.0.0", description=self.description, rungs=self.rungs,
                       metadata={f"lbl:{k}": v for k, v in self.labels.items()})
        return dict(id="main" if main else f"prog_{self.key}", name=self.name, kind="main" if main else "program",
                    description=self.description, calls=list(calls), program=program)
