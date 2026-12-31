"""Run the compiled Rust glass callback between stock game routines in Unicorn.

Synthetic ECS objects, a small item DB and an identity material lookup replace
the live renderer. Stock mapping, sorting, tint priority and final per-window
writes run on the emulated CPU. No game process, saves or physical game edits.
"""

import ast
import re
import struct
import subprocess
import unittest
from functools import cache

from gameplay_checks import (
    BASE,
    CAT,
    COMP,
    DB,
    ID,
    ITEMS,
    LIVE_SLOTS,
    MEM,
    OUT,
    PE,
    ROOT,
    ROWS,
    STACK,
    UC_HOOK_CODE,
    UC_X86_REG_R8,
    UC_X86_REG_R9,
    UC_X86_REG_RCX,
    UC_X86_REG_RDX,
    UC_X86_REG_RIP,
    UC_X86_REG_RSP,
    VEH,
    GameFixture,
    pefile,
    rel32,
    valiant_parts,
)
from unicorn.x86_const import UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM6
from window_metadata import BLUE, CYAN, FRONT_BACK, LIMO, POLICE, STOCK, Windows

MIRROR = 0x20000000  # alias for game pointers passed to the test SDK
COLLECT = 0x0558DD90
BUILD = 0x0377A4C0
APPLY = 0x0377C430
ARRAY = MEM + 0x2000
LOOKUP = MEM + 0x8000
MASKS = MEM + 0x8400
PIGMENTS = MEM + 0x9000
MAPS = STACK - 0x1388 - 64 + 0x360
SELECT = MAPS + 0x808
TRAILING = tuple(MEM + 0x10000 + 0x1000 * i for i in range(5))
VT = {1: 0x063E0E60, 0: 0x063E0EC0, 0x86: 0x063E73C0}
SOURCES = (0xA1EEF4F7, 0xB43D1993, 0xB883221F)
SOURCE = (ROOT / "src/glass.rs").read_text(encoding="utf-8")
GUARDS = [
    (int(addr, 16), ast.literal_eval(value))
    for addr, value in re.findall(r'\(\s*(0x\w+),\s*(b".*?")\s*,?\s*\)', SOURCE)
]


@cache
def host_image():
    # Always compile the actual current src/glass.rs, with only the SDK,
    # host logging and guarded read primitive provided by the test fixture.
    output = ROOT / ".build/glass-host.dll"
    subprocess.run(
        [
            "rustc",
            "--edition",
            "2021",
            "--crate-type",
            "cdylib",
            "-Cpanic=abort",
            "-Copt-level=s",
            "-Clto=fat",
            "-Ccodegen-units=1",
            "-Clinker=rust-lld",
            "-Clink-arg=/NOENTRY",
            "-Clink-arg=/NODEFAULTLIB",
            "-Clink-arg=/BASE:0x40000000",
            "verify/glass_host.rs",
            "-o",
            str(output),
        ],
        cwd=ROOT,
        check=True,
    )
    return pefile.PE(str(output))


class Render(GameFixture):
    def __init__(self, windows, body=POLICE, key=FRONT_BACK, sorted_db=True):
        super().__init__()
        self.windows = windows
        self.body = body
        self.hook = 0
        self.observed = []
        self.free = MEM + 0x30000
        self.descriptors = {}
        self.entries = {}

        # Map the entryless test build as data, never load it in Windows.
        host = host_image()
        start = host.OPTIONAL_HEADER.ImageBase
        self.vm.mem_map(start, host.OPTIONAL_HEADER.SizeOfImage)
        self.vm.mem_write(start, bytes(host.get_memory_mapped_image()))
        self.api = {s.name.decode(): start + s.address for s in host.DIRECTORY_ENTRY_EXPORT.symbols}

        for addr, size in [
            (BUILD, 0x107E),
            (COLLECT, 0x417),
            (0x0328A410, 0x57A),
            (0x0377C720, 0x57A),
            (APPLY, 0x2EB),
            (0x032EA310, 0x98),
            (0x04E68240, 0xA0),
            (0x0615945E, 1),
            (0x00301860, 0x17),
        ]:
            self.map(addr, size)
            self.vm.mem_write(addr, PE.get_data(addr, size))
        for addr, size in [(COLLECT, 0x417), (0x0377A528, 5), *[(a, len(b)) for a, b in GUARDS]]:
            self.map(MIRROR + addr, size)
            self.vm.mem_write(MIRROR + addr, PE.get_data(addr, size))
        for at in VT.values():
            check = struct.unpack("<Q", PE.get_data(at, 8))[0] - PE.OPTIONAL_HEADER.ImageBase
            self.map(MIRROR + at, 8)
            self.map(MIRROR + check, 0x15)
            self.put(MIRROR + at, "Q", MIRROR + check)
            self.vm.mem_write(MIRROR + check, PE.get_data(check, 0x15))
        self.map(0x063E2020, 24)
        self.put(0x063E2030, "Q", 0x04E683C0)
        self.map(0x05647140, 1)
        self.vm.mem_write(0x05647140, b"\xc3")  # stack probe, keep RAX
        self.map(0x05F40570, 1)
        self.vm.mem_write(0x05F40570, b"\xc3")

        def move(dst, src, count):
            assert 0 < count <= 0x800
            self.vm.mem_write(dst, self.data(src, count))
            return dst

        self.helpers[0x05F40570] = move
        self.map(MIRROR + 0x0AB83EB8, 16)
        self.put(MIRROR + 0x0AB83EB8, "QQ", CAT, DB)
        self.map(0x08FE1188, 8)
        self.put(0x08FE1188, "Q", PIGMENTS)
        self.put(COMP + 0x2E0, "I", BASE)
        self.put(COMP + 0x280, "Q", MASKS)
        self.put(COMP + 0x260 + 16, "I", 1 << 6)
        for i, chassis in enumerate([STOCK, POLICE]):
            self.item(DB + 0x100 + i * 0x100, chassis, 0xD418625E, windows.bodies[chassis])
        self.put(CAT + 0x14, "IQBB", 2, ROWS, 1, int(not sorted_db))
        self.put(ROWS, "II", *((0x100, 0x200) if sorted_db else (0x200, 0x100)))
        self.pick(key)

        def at_collector(vm, address, size, _):
            if self.hook:
                vm.reg_write(UC_X86_REG_RIP, self.hook)

        def original(vm, address, size, _):
            args = [
                vm.reg_read(r)
                for r in (UC_X86_REG_RCX, UC_X86_REG_RDX, UC_X86_REG_R8, UC_X86_REG_R9)
            ]
            args.extend(struct.unpack("<4Q", self.data(vm.reg_read(UC_X86_REG_RSP) + 40, 32)))
            self.observed.append(tuple(args))

        for addr, callback in [(COLLECT, at_collector), (MIRROR + COLLECT, original)]:
            self.vm.hook_add(UC_HOOK_CODE, callback, begin=addr, end=addr)

        # This Unicorn build lacks AVX2 broadcast and misinterprets the
        # three-operand byte compare. Only emulate these two SIMD operations.
        def broadcast(vm, address, size, _):
            constant = address == 0x0377A56D
            byte = self.data(0x0615945E, 1)[0] if constant else vm.reg_read(UC_X86_REG_XMM0) & 255
            vm.reg_write(
                UC_X86_REG_XMM6 if constant else UC_X86_REG_XMM0, byte * (2**128 - 1) // 255
            )
            vm.reg_write(UC_X86_REG_RIP, address + (9 if constant else 5))

        for addr in [0x0377A56D, 0x0377A62B, 0x0377C5A1]:
            self.vm.hook_add(UC_HOOK_CODE, broadcast, begin=addr, end=addr)

        def compare(vm, address, size, _):
            xor = vm.reg_read(UC_X86_REG_XMM0) ^ vm.reg_read(UC_X86_REG_XMM1)
            result = bytes(255 if b == 0 else 0 for b in xor.to_bytes(16, "little"))
            vm.reg_write(UC_X86_REG_XMM2, int.from_bytes(result, "little"))
            vm.reg_write(UC_X86_REG_RIP, address + 4)

        for addr in [0x0377A640, 0x0377C5B5]:
            self.vm.hook_add(UC_HOOK_CODE, compare, begin=addr, end=addr)

    def alloc(self, size):
        start = self.free
        self.free += (size + 7) & ~7
        assert self.free < MEM + 0x40000
        return start

    def item(self, addr, key, slot, traits):
        self.entries[key] = addr
        self.put(addr + 0x10, "Q", addr + 0x80)
        self.put(addr + 0x19, "B", 1)
        self.put(addr + 0x20, "I", key)
        self.put(addr + 0x8C, "I", slot)
        refs = self.alloc(8 * len(traits))
        types = self.alloc(4 * len(traits))
        self.put(addr + 0x2C, "IQ", len(traits), refs)
        self.put(addr + 0x50, "Q", types)
        mask = 0
        for i, h in enumerate(traits):
            holder = self.alloc(0x30)
            p = self.alloc(0x30)
            self.put(refs + 8 * i, "Q", holder)
            self.put(holder + 0x10, "Q", p)
            self.descriptors[h] = p
            if h in self.windows.maps:
                kind = 1
                group, priority, indices = self.windows.maps[h]
                self.put(p + 0x10, "IIIIQ", group, priority, len(indices), len(indices), p + 0x28)
                self.vm.mem_write(p + 0x28, bytes(indices))
                mask |= 2
            elif h in self.windows.selectors:
                kind = 0
                channel, group, priority, flags = self.windows.selectors[h]
                self.put(p + 0x10, "IIII3B", channel, group, priority, 1, 0, 1, flags)
                mask |= 1
            elif h in self.windows.colours:
                kind = 0x86
                self.put(p + 0x10, "II", *self.windows.colours[h])
                self.put(addr + 0x68, "I", 1 << 6)
            else:
                # The remaining body traits are unrelated to the tint.
                kind = 0x86
            self.put(types + 4 * i, "I", kind)
            self.put(p, "QI", MIRROR + VT[kind], h)
        return mask

    def pick(self, key):
        self.free = MEM + 0x39000
        self.key = key
        parts = self.windows.presets[key]
        self.put(COMP + 0x304, "IQ", 1 + len(parts), ITEMS)
        self.put(ITEMS, "Q", self.entries[self.body])
        self.put(MASKS, "B", 2)
        for i, t in enumerate(parts, 1):
            addr = MEM + 0x21000 + i * 0x100
            self.vm.mem_write(addr, bytes(0x100))
            trait_mask = self.item(addr, t, self.windows.slots[t], self.windows.parts[t])
            self.put(ITEMS + 8 * i, "Q", addr)
            self.put(MASKS + i, "B", trait_mask)
        # Identity lookup: preserve the selected material key as an observable
        # result. No claim is made about colour values or GPU pixels.
        pigments = sorted(
            {
                self.windows.colours[h][0]
                for h in self.windows.descriptors(key)
                if h in self.windows.colours
            }
        )
        self.put(PIGMENTS + 0x14, "IQ", len(pigments), PIGMENTS + 0x40)
        for i, pigment in enumerate(pigments):
            offset = 0x500 + i * 0x100
            self.put(PIGMENTS + 0x40 + i * 4, "I", offset)
            self.put(DB + offset + 0x10, "Q", DB + offset + 0x80)
            self.put(DB + offset + 0x19, "B", 1)
            self.put(DB + offset + 0x20, "I", pigment)
            self.put(DB + offset + 0x8C, "I", pigment)

    def arm(self, ident=ID, body=POLICE):
        self.hook = self.call(self.api["select_car"], ident, body, limit=500000)
        return bool(self.hook)

    def prepare(self):
        self.observed.clear()
        # A stock hash table with one bucket and three preallocated channels.
        self.vm.mem_write(ARRAY, bytes(0x2E10))
        self.vm.mem_write(ARRAY, bytes([0x80]) * 16)
        self.put(LOOKUP, "IIQ", 1, 3, ARRAY)
        for i, channel in enumerate(SOURCES):
            self.put(ARRAY + i, "B", channel & 127)
            entry = ARRAY + 16 + i * 0x2E0
            self.put(entry, "I", channel)
            for offset in (0x8, 0x158, 0x2A8):
                vector = entry + offset
                self.put(vector, "IIQ", 40, 0, vector + 16)
        for addr in TRAILING:
            self.put(addr, "IIQ", 64, 0, addr + 16)
        self.put(STACK + 40, "3Q", *TRAILING[2:])
        self.vm.mem_write(OUT, bytes(0x1000))

    def render(self):
        self.prepare()
        self.call(BUILD, COMP, LOOKUP, TRAILING[0], TRAILING[1], limit=500000)
        if self.hook:
            assert self.observed == [(COMP, MAPS, SELECT, *TRAILING)], self.observed
        self.call(APPLY, COMP, OUT, LOOKUP, limit=500000)
        return struct.unpack("<4I", self.data(OUT + 0xF04, 16))

    def scratch(self, have=(), filler=0, cap=256, selectors=5, shift=0, header=None):
        # Exercise the compiled callback with initialized test buffers. Let the
        # stock collector contribute its normal body and five selector rows.
        self.pick(self.key)
        self.prepare()
        addr = MEM + 0x26000
        other = addr + 0x808 + shift
        self.vm.mem_write(addr - 8, bytes([0xCC]) * 0x1040)
        existing = [self.descriptors[0x0D8E304D]] * filler
        existing += [self.descriptors[h] for h in have]
        self.put(addr, "II", cap, len(existing))
        if existing:
            self.put(addr + 8, str(len(existing)) + "Q", *existing)
        self.put(other, "II", 256, 0)
        for i in range(1, 8):
            mask = self.data(MASKS + i, 1)[0]
            if mask == 1:
                if selectors == 0:
                    self.put(MASKS + i, "B", 0)
                else:
                    selectors -= 1
        self.put(STACK + 40, "4Q", *TRAILING[1:])
        if header is not None:
            # Empty collector input for malformed header tests.
            self.vm.mem_write(MASKS, bytes(8))
            self.put(addr, "II", cap, header)
        self.call(self.hook, COMP, addr, other, TRAILING[0], limit=500000)
        assert self.data(addr - 8, 8) == b"\xcc" * 8
        assert self.u32(other) == 256
        assert self.data(other + 8 + 5 * 8, 16) == bytes([0xCC]) * 16
        assert self.data(other + 0x808, 8) == b"\xcc" * 8
        assert struct.unpack(f"<{len(existing)}Q", self.data(addr + 8, len(existing) * 8)) == tuple(
            existing
        )
        return self.u32(addr + 4)


class WindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.w = Windows()

    def test_build_signatures_and_types(self):
        self.assertEqual(rel32(0x0377A528), COLLECT)
        self.assertEqual(rel32(0x013F5BF6), BUILD)
        self.assertEqual(rel32(0x013F5D90), APPLY)
        self.assertEqual(len(GUARDS), 16)
        for addr, expected in GUARDS:
            self.assertEqual(PE.get_data(addr, len(expected)), expected, hex(addr))
        for kind, vt in VT.items():
            rva = struct.unpack("<Q", PE.get_data(vt, 8))[0] - PE.OPTIONAL_HEADER.ImageBase
            self.assertEqual(PE.get_data(rva, 2), b"\x81\xfa")
            kind_id = PE.get_data(rva + 2, 4)
            self.assertIn(kind_id + struct.pack("<I", kind), PE.get_data(0x0616EF80, 0x490))
        self.assertFalse(hasattr(host_image(), "DIRECTORY_ENTRY_IMPORT"))
        self.assertEqual(host_image().OPTIONAL_HEADER.AddressOfEntryPoint, 0)

    def test_stock_data_and_reference_previews(self):
        w = self.w
        self.assertEqual(len(w.maps), 720)
        self.assertEqual([len(w.bodies[b]) for b in (STOCK, POLICE)], [89, 4])
        groups = {v[1] for v in w.selectors.values()}
        ids = {k for k, v in w.maps.items() if v[0] in groups}
        self.assertEqual(ids, {0xECDB0E28, 0x7B10BBDE, 0x2E44C03E, 0x66337E04, 0x7EED8DBC})
        self.assertTrue(ids.issubset(w.bodies[STOCK]))
        self.assertTrue(ids.isdisjoint(w.bodies[POLICE]))
        self.assertEqual(
            w.presets[FRONT_BACK],
            (0x951D9C0C, 0x3D6B5B2B, 0xDE6C6DB6, 0x83F17461, 0x19F49B7B, 0x876F6D18, 0xA139DA57),
        )
        self.assertEqual(len({w.expected(k) for k in w.presets}), 27)
        self.assertEqual(len({w.expected(k) for k in [FRONT_BACK, LIMO, BLUE, CYAN]}), 4)

    def test_all_28_appearances_match_stock_for_each_pane(self):
        car = Render(self.w)
        civil = Render(self.w, STOCK)
        self.assertEqual(car.render(), (0,) * 4)
        self.assertTrue(car.arm())
        for key in self.w.presets:
            with self.subTest(preset=hex(key)):
                car.pick(key)
                civil.pick(key)
                inputs = [
                    (COMP, 0x400),
                    (ITEMS, 64),
                    (CAT, 0x2000),
                    (MEM + 0x21000, 0x900),
                    (MEM + 0x30000, 0xA000),
                ]
                before = [car.data(*r) for r in inputs]
                expected = self.w.expected(key)
                self.assertEqual(civil.render(), expected)
                self.assertEqual(car.render(), expected)
                self.assertEqual(car.u32(OUT + 0xF00), 3)
                self.assertEqual([car.data(*r) for r in inputs], before)
                self.assertEqual(car.u32(MAPS + 4), 6)
                self.assertEqual(car.u32(SELECT + 4), 5)
                for x in TRAILING:
                    self.assertEqual(car.u32(x + 4), 0)

    def test_scroll_cancel_and_unsorted_catalog(self):
        f = Render(self.w, sorted_db=False)
        self.assertTrue(f.arm())
        for key in (FRONT_BACK, LIMO, BLUE, CYAN, FRONT_BACK, LIMO, FRONT_BACK):
            f.pick(key)
            self.assertEqual(f.render(), self.w.expected(key))

    def test_complete_valiant_reference_keeps_all_126_ids_and_paint_inputs(self):
        f = Render(self.w)
        self.assertTrue(f.arm())
        original = valiant_parts()
        self.assertEqual(len(original), 126)
        self.assertTrue({POLICE, 0x3074256E, 0x5D95D924, 0x37691CAD, 0xE98F6CA0} <= set(original))
        for key in [FRONT_BACK, LIMO, BLUE, CYAN, FRONT_BACK]:
            f.pick(key)
            active = [POLICE, *self.w.presets[key]]
            masks = dict(zip(active, f.data(MASKS, 8), strict=True))
            swaps = dict(zip(self.w.presets[FRONT_BACK], self.w.presets[key], strict=True))
            for i, item in enumerate(original):
                part = swaps.get(item, item)
                if part not in f.entries:
                    # Preserve the other IDs. Their unrelated traits and
                    # two unresolved slot numbers are synthetic.
                    f.item(MEM + 0x22000 + 256 * i, part, LIVE_SLOTS.get(part, 0x9000 + i), ())
                f.put(ITEMS + 8 * i, "Q", f.entries[part])
                f.put(MASKS + i, "B", masks.get(part, 0))
            f.put(COMP + 0x304, "I", len(original))
            regions = [
                (ITEMS, 8 * 126),
                (MASKS, 126),
                (MEM + 0x21000, 0xF000),
                (MEM + 0x30000, 0xA000),
                (DB, 0x1000),
                (COMP, 0x600),
            ]
            before = [f.data(*r) for r in regions]
            self.assertEqual(f.render(), self.w.expected(key))
            self.assertEqual([f.data(*r) for r in regions], before)

    def test_changed_branch_belongs_to_another_mod_on_unload(self):
        f = Render(self.w)
        self.assertTrue(f.arm())
        f.vm.mem_write(MIRROR + 0x0377A528, bytes(5))
        self.assertEqual(f.call(f.api["remove_mod"], 0), f.hook)
        self.assertEqual(f.render(), (0,) * 4)

    def test_wrong_owner_kit_and_ordinary_cars(self):
        f = Render(self.w)
        self.assertFalse(f.arm(ident=0))
        self.assertFalse(f.arm(body=STOCK))
        self.assertTrue(f.arm())
        f.put(VEH + 0x9C, "I", ID ^ 0x400000)
        self.assertEqual(f.render(), (0,) * 4)
        f.put(VEH + 0x9C, "I", ID)
        f.put(COMP + 0x2E0, "I", 0xBADBDC96)
        self.assertEqual(f.render(), (0,) * 4)
        f.put(COMP + 0x2E0, "I", BASE)
        f.put(ITEMS, "Q", f.entries[STOCK])
        self.assertEqual(f.render(), self.w.expected(FRONT_BACK))
        self.assertEqual(f.u32(MAPS + 4), 82)
        f.put(ITEMS, "Q", f.entries[POLICE])
        f.put(COMP + 0x304, "I", 9)
        f.put(ITEMS + 64, "Q", f.entries[STOCK])
        self.assertEqual(f.render(), (0,) * 4)

    def test_exit_and_unload(self):
        f = Render(self.w)
        self.assertTrue(f.arm())
        self.assertEqual(f.render(), self.w.expected(FRONT_BACK))
        f.call(f.api["clear_car"], 0)
        self.assertEqual(f.render(), (0,) * 4)
        self.assertTrue(f.arm())
        self.assertEqual(f.render(), self.w.expected(FRONT_BACK))
        self.assertEqual(f.call(f.api["remove_mod"], 0), 0)
        self.assertEqual(f.render(), (0,) * 4)

    def test_invalid_or_reloaded_donor_does_not_change_arrays(self):
        for where in ("changed stock ID", "index", "vtable", "duplicate group", "null"):
            with self.subTest(damage=where):
                f = Render(self.w)
                self.assertTrue(f.arm())
                p = f.descriptors[0x7EED8DBC]
                if where == "changed stock ID":
                    f.put(f.entries[STOCK] + 0x20, "I", POLICE)
                elif where == "index":
                    f.put(p + 0x28, "B", 9)
                elif where == "vtable":
                    f.put(p, "Q", MIRROR + VT[0])
                elif where == "duplicate group":
                    f.put(p + 0x10, "I", 0x3156AA4F)
                else:
                    f.put(p + 0x20, "Q", 0)
                self.assertEqual(f.render(), (0,) * 4)
                self.assertEqual(f.u32(MAPS + 4), 1)

    def test_capacity_existing_bindings_and_malformed_lists(self):
        f = Render(self.w)
        self.assertTrue(f.arm())
        ids = [0xECDB0E28, 0x7B10BBDE, 0x2E44C03E, 0x66337E04, 0x7EED8DBC]
        self.assertEqual(f.scratch(have=ids[:2]), 6)
        self.assertEqual(f.scratch(have=ids), 6)
        self.assertEqual(f.scratch(have=[ids[1], ids[1]]), 3)
        self.assertEqual(f.scratch(filler=250), 256)
        self.assertEqual(f.scratch(filler=251), 252)
        self.assertEqual(f.scratch(filler=255), 256)
        self.assertEqual(f.scratch(cap=32), 1)
        self.assertEqual(f.scratch(shift=8), 1)
        self.assertEqual(f.scratch(header=257), 257)
        self.assertEqual(f.scratch(selectors=4), 1)

    def test_incomplete_or_custom_colour_channels_leave_preview_alone(self):
        for offset, value in [(0x10, 0xBAD), (0x14, 0x3156AA4F), (0x22, 1)]:
            f = Render(self.w)
            self.assertTrue(f.arm())
            f.put(f.descriptors[0x94003EE1] + offset, "B" if offset == 0x22 else "I", value)
            self.assertEqual(f.render(), (0,) * 4)
            self.assertEqual(f.u32(MAPS + 4), 1)

    def test_wrong_build_changed_collector_or_donor_refused(self):
        for addr in [GUARDS[0][0], 0x0377A528, VT[0], VT[1]]:
            f = Render(self.w)
            f.vm.mem_write(MIRROR + addr, bytes(1))
            self.assertFalse(f.arm())
        f = Render(self.w)
        f.put(f.descriptors[0x7EED8DBC] + 0x14, "I", 99)
        self.assertFalse(f.arm())


if __name__ == "__main__":
    unittest.main(verbosity=2)
