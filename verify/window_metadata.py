"""Read the build 1.0.2.1 stock window definitions without extracting assets."""

import struct
import zlib
from pathlib import Path

PACKS = Path(__file__).resolve().parents[3] / "build" / "packs.rpf"
STOCK, POLICE = 0x5CB36189, 0xA54C4888
FRONT_BACK, LIMO, BLUE, CYAN = 0xB17667D3, 0xCA30C7B9, 0x9BD02262, 0x77551085


def fields(data, at, fmt="I"):
    return struct.unpack_from("<" + fmt, data, at)


def metadata(offset, count=0x40000):
    with PACKS.open("rb") as stream:
        stream.seek(offset)
        return zlib.decompress(stream.read(count))


class Table:
    def __init__(self, data):
        self.data = data
        start = fields(data, 0x38)[0] & 0xFFFFFFF
        length = fields(data, 0x48, "H")[0]
        self.blocks = {}
        for i in range(length):
            key, size, ptr = fields(data, start + 16 * i, "IIQ")
            self.blocks[i + 1] = (key, size, ptr & 0xFFFFFFF)

    def records(self, tag, stride):
        for kind, size, start in self.blocks.values():
            if kind == tag:
                assert size % stride == 0
                yield from range(start + 8, start + size, stride)

    def array(self, at, fmt="I"):
        length, capacity, ptr = fields(self.data, at, "IIQ")
        if not length:
            return ()
        _, size, start = self.blocks[ptr & 0xFFFFF]
        skip = ptr >> 20
        assert length <= capacity and skip + length * struct.calcsize(fmt) <= size
        return fields(self.data, start + skip, str(length) + fmt)


class Windows:
    def __init__(self):
        shared = Table(metadata(0x9138010))
        self.maps = {
            fields(shared.data, i)[0]: (
                *fields(shared.data, i + 8, "II"),
                shared.array(i + 16, "B"),
            )
            for i in shared.records(0x6225734F, 40)
        }
        bulk = Table(metadata(0xA934010, 9105758))
        assert len(bulk.data) == 26083328
        self.bodies = {}
        for at, expected in [(0xB75550, STOCK), (0xB75598, POLICE)]:
            assert fields(bulk.data, at, "II") == (expected, 0xD418625E)
            self.bodies[expected] = bulk.array(at + 40)

        slots = {}
        self.parts, self.selectors, self.colours, self.recipes = {}, {}, {}, {}
        for n in [*range(8), 10, 9]:
            data = metadata(0x8D6C010 if n == 9 else 0x9414010 + 4096 * n)
            table = Table(data)
            for i in table.records(0x501FF112, 40):
                self.selectors[fields(data, i)[0]] = (
                    *fields(data, i + 8, "III"),
                    fields(data, i + 26, "B")[0],
                )
            for i in table.records(0xEC982B65, 24):
                self.colours[fields(data, i)[0]] = fields(data, i + 8, "II")
            limits = {4: (0x3F8, 0x4D0), 9: (0x848, 0xC20), 10: (0xAD8, 0xF70)}
            recipe_rows = {fields(data, at)[0]: at for at in range(*limits.get(n, (0, 0)), 32)}
            for i in table.records(0x0CAEF606, 72):
                item, slot = fields(data, i, "II")
                slots[item] = slot
                traits = table.array(i + 40)
                self.parts[item] = traits
                if recipe_rows:
                    at = recipe_rows[traits[0]]
                    self.recipes[item] = table.array(at + 8)
        self.presets = {i: self.expand(i) for i in self.recipes if slots[i] == 0x8FA5BFC6}
        assert len(self.presets) == 28
        self.slots = slots

    def expand(self, key):
        if key not in self.recipes:
            return (key,)
        return tuple(v for child in self.recipes[key] for v in self.expand(child))

    def descriptors(self, key):
        return [v for part in self.presets[key] for v in self.parts[part]]

    def expected(self, key):
        # Independent oracle. For each glass group use the value selected by
        # the stock channel and the destination from the civil chassis.
        traits = self.descriptors(key)
        values = {self.colours[h][1]: self.colours[h][0] for h in traits if h in self.colours}
        targets = {v[1]: values[v[0]] for h in traits if (v := self.selectors.get(h))}
        result = [None] * 4
        for h in self.bodies[STOCK]:
            if h in self.maps:
                group, priority, indices = self.maps[h]
                if group in targets and priority == 2:
                    result[indices[0]] = targets[group]
        assert all(result)
        return tuple(result)
