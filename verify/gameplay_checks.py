"""Read-only checks on build 1.0.2.1, with isolated CPU emulation.

Run from PoliceRegistration with pefile, capstone and unicorn available.
No game process, game saves, real user data, or on-disk executable patches.
Only the small gameplay routines below are mapped. Vehicle objects, mod
definitions, the memory copy, and external services are test doubles.
"""

import ast
import csv
import json
import re
import struct
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / ".build" / "valiant-verify-deps"))
import pefile
from capstone import CS_ARCH_X86, CS_MODE_64, Cs
from unicorn import UC_ARCH_X86, UC_HOOK_CODE, UC_MODE_64, Uc
from unicorn.x86_const import (
    UC_X86_REG_GS_BASE,
    UC_X86_REG_R8,
    UC_X86_REG_R9,
    UC_X86_REG_RAX,
    UC_X86_REG_RCX,
    UC_X86_REG_RDX,
    UC_X86_REG_RIP,
    UC_X86_REG_RSP,
)

GAME = ROOT.parent.parent / "build" / "game_scarlett_master.exe"
PE = pefile.PE(str(GAME), fast_load=True)
DIS = Cs(CS_ARCH_X86, CS_MODE_64)
KIT_SET = 0x03D452C0
POLICE, BASE = 0xBADBDC96, 0xC26DB349
LAW, SHOP = 0x79FBB0C5, 0xD21F1E31
# Synthetic addresses, outside the game's RVA range.
MEM = 0x10000000
COMP, VEH, FLAGS, LAW_DATA, HANDLE = [MEM + i * 0x1000 for i in range(5)]
CAT, ROWS, DB, TAG_MAP, TAGS = [MEM + i * 0x1000 for i in range(5, 10)]
META, ITEMS, PARAMS = MEM + 0xA000, MEM + 0xB000, MEM + 0xC000
END = MEM + 0xFFFF
STACK = MEM + 0x1F008
ID = 0x40001
OUT, ALL_PARTS, OFFERS = MEM + 0xD000, MEM + 0x20000, MEM + 0x30000
ADD, REMOVE, HEAP, VTABLE = MEM + 0x10000, MEM + 0x11000, MEM + 0x12000, MEM + 0x13000
SYNC, SYNC_OUT = MEM + 0x14000, MEM + 0x15000
BUMPER, FRONT_TINT, RIMS = 0xE7A4B1F5, 0x75139CD6, 0x5FBD8E4D
CANARDS = (0x0CBFF54B, 0x77524E5A, 0xBB82D9DA)
TINTS = (0x2B1C3691, 0x3D6B5B2B, 0x2FA4BF9E)
REFERENCE = json.loads((ROOT / "registry/valiant_slots.json").read_text(encoding="utf-8"))
LIVE_SLOTS = {int(k, 16): int(v, 16) for k, v in REFERENCE["slots"].items()}
SURFACE_SLOTS = {int(k, 16): int(v, 16) for k, v in REFERENCE["surface_slots"].items()}


def wheel_defs():
    source = (ROOT / "src/wheels.rs").read_text(encoding="utf-8")
    numbers = {
        key: int(value, 16)
        for key, value in re.findall(r"pub const (\w+): u32 = 0x([0-9A-F]{8});", source)
    }

    def array(key):
        body = re.search(rf"pub const {key}: [^=]+ = \[([^]]+)\];", source).group(1)
        tokens = [s.strip() for s in re.sub(r"//.*", "", body).split(",") if s.strip()]
        return [numbers[s] if s in numbers else int(s, 16) for s in tokens]

    return numbers, array


def valiant_parts():
    # Read a literal fixture from the local Save Garage research reference.
    # No imported third-party code and no player saves.
    path = ROOT / ".build" / "garagepolicevariants.py"
    tree = ast.parse(path.read_text(encoding="utf-8"))
    records = next(
        ast.literal_eval(n.value)
        for n in tree.body
        if isinstance(n, ast.Assign) and n.targets[0].id == "VARIANTS"
    )
    return next(
        row["parts"]
        for row in records
        if row["model"] == 0x1044926F
        and row["preset"] == 0x1F500350
        and row["police_spec"] == POLICE
    )


def option_rows():
    source = (ROOT / "src/valiant_rule.rs").read_text(encoding="utf-8")
    rows = re.findall(r"0x([A-F0-9]{8}), // (tempesta_\w+)", source)
    return [(int(key, 16), name) for key, name in rows]


def part_id(name):
    value = 0
    for byte in name.lower().encode("ascii"):
        value = (value + byte) & 0xFFFFFFFF
        value = (value + (value << 10)) & 0xFFFFFFFF
        value ^= value >> 6
    value = (value + (value << 3)) & 0xFFFFFFFF
    value ^= value >> 11
    return (value + (value << 15)) & 0xFFFFFFFF


def rel32(rva, opcode=0xE8):
    data = PE.get_data(rva, 5)
    assert data[0] == opcode
    target = rva + 5 + struct.unpack("<i", data[1:])[0]
    instruction = next(DIS.disasm(data, rva))
    assert instruction.mnemonic == ("jmp" if opcode == 0xE9 else "call")
    assert int(instruction.op_str, 16) == target
    return target


class GameFixture:
    def __init__(self):
        self.vm = Uc(UC_ARCH_X86, UC_MODE_64)
        self.vm.mem_map(MEM, 0x40000)
        self.pages = set()
        self.events = []
        self.free_blocks = list(range(HEAP, VTABLE, 0x100))
        self.allocated = set()
        self.sync_present = True
        self.helpers = {}
        # The real game functions for spec selection, flag aggregation, kit
        # and law classification, stolen / wanted state, and vehicle detection.
        for rva, size in (
            (KIT_SET, 0x18E),
            (0x03D452A0, 0x14),
            (0x00DDC560, 5),
            (0x04ECE580, 0x10),
            (0x00EF3FB0, 5),
            (0x00890730, 0x23),
            (0x0010A3C0, 0x7B),
            (0x032EBD00, 0x36),
            (0x001A2A90, 0x43),
            (0x0506C670, 0x39),
            (0x04AA8490, 0x43),
            (0x04AB3520, 0x43),
            (0x0213B5B0, 0xFD),
            (0x04AA6DE0, 0x4D),
            (0x04A9CFF0, 0x12B),
            (0x03C1C010, 0x13D),
            (0x03016130, 0xA6),
            (0x030190D1, 0x22),
            (0x030191B9, 7),
            (0x0301927D, 4),
            (0x03816DB0, 0x3DE),
            (0x03817A10, 0x1AE),
            (0x03817190, 0x873),
            (0x032ECB40, 0x8BA),
            (0x0036B6C0, 5),
            (0x04AB35E0, 0x53),
            (0x01244DC0, 0x7E),
            (0x00019DA0, 3),
            (0x04AAE1A0, 0x78),
            (0x0447B0C0, 0x54),
            (0x01079700, 0x1B),
            (0x04ABE000, 0x4D),
            (0x03D1E490, 0xD0),
            (0x03D1E560, 0x449),
            (0x03D1E9B0, 0x30),
            (0x03D1ED80, 0x67),
            (0x03D1E200, 0x28A),
            (0x03812A30, 0x48D),
            (0x055BDC10, 0x35),
            (0x055BDC50, 0x23),
            (0x032EB440, 0x12),
            (0x052930D0, 0x35),
            (0x04E682E0, 0xC8),
            (0x04E683B0, 0xF),
            (0x04E683C0, 0x42),
            (0x04AAADF0, 0x28),
            (0x03817BC0, 0xE8),
            (0x04AAA8C0, 0x231),
        ):
            self.map(rva, size)
            self.vm.mem_write(rva, PE.get_data(rva, size))

        # Stubs for the host's object pools and metadata notifications.
        def component(out):
            def get(entity_id, *_):
                assert entity_id == ID
                return out

            return get

        def entity(handle, *_):
            assert self.data(handle, 16) == self.data(HANDLE, 16)
            return VEH

        def copy(dst, src, count):
            if dst == COMP + 0x3D0 and count == 0x84:
                self.events.append(("properties", src))
            else:
                assert dst in self.allocated and src in self.allocated and count <= 0x100
            self.vm.mem_write(dst, self.data(src, count))
            return dst

        def update(params, group, block):
            assert params == PARAMS and group == 2
            self.events.append(("metadata", block))
            return 0

        def find_record(serial, ref, _):
            assert serial == 55
            if self.sync_present:
                self.put(ref, "QQB", SYNC, 0xABC, 1)
            return int(self.sync_present)

        def alloc(align, count, _):
            assert align in (4, 8) and count <= 0x100 and self.free_blocks
            ptr = self.free_blocks.pop()
            assert ptr not in self.allocated
            self.allocated.add(ptr)
            return ptr

        def free(ptr, *_):
            self.allocated.remove(ptr)
            self.vm.mem_write(ptr, b"\xdd" * 0x100)
            self.free_blocks.append(ptr)
            return 0

        def refresh(comp, *_):
            assert comp == COMP
            self.events.append(("refresh", comp))
            return 0

        for rva, cb in (
            (0x05F40560, copy),
            (0x04DB6340, component(FLAGS)),
            (0x008A1820, component(PARAMS)),
            (0x00F41FC0, update),
            (0x00D35050, entity),
            (0x00350170, entity),
            (0x04E68150, component(COMP)),
            (0x01967A40, component(LAW_DATA)),
            (0x04E681D0, component(COMP)),
            (0x04FC0920, component(LAW_DATA)),
            (0x05000130, component(1)),
            (0x02B241F0, find_record),
            (0x04D9C140, alloc),
            (0x04D9C130, free),
            (0x0D000000, refresh),
        ):
            self.map(rva, 1)
            self.vm.mem_write(rva, b"\xc3")
            self.helpers[rva] = cb
        self.vm.hook_add(UC_HOOK_CODE, self.callback)
        for loc, ptr in ((0x0A922F20, CAT), (0x0AB83EC0, DB), (0x08566280, TAG_MAP)):
            self.map(loc, 8)
            self.put(loc, "Q", ptr)
        self.put(COMP + 8, "Q", VEH | 2)
        self.put(COMP, "Q", VTABLE)
        self.put(VTABLE + 0x20, "Q", 0x0D000000)
        self.put(FLAGS + 0x140, "I", 0xC88C943D)
        self.put(VEH + 0x30, "B", 2)
        self.put(VEH + 0x9C, "I", ID)
        self.put(HANDLE, "QQ", 6, 19)
        self.put(COMP + 0x2E0, "II", POLICE, 0xC88C943D)
        self.put(CAT + 0x14, "IQ", 2, ROWS)
        self.put(ROWS, "II", 0x100, 0x300)
        self.put(TAG_MAP + 0x10, "Q", TAG_MAP + 0x100)
        self.put(TAG_MAP + 0x3C, "I", 160)
        self.put(TAG_MAP + 0x114, "IQ", 3, TAGS)
        # Example indices only. The real game builds its tag table dynamically.
        self.put(TAGS, "III", LAW, SHOP, 0x11223344)
        for index, key in enumerate((POLICE, BASE)):
            row = DB + 0x100 + index * 0x200
            meta = META + index * 0x200
            self.put(row + 0x19, "B", 1)
            self.put(row + 0x20, "I", key)
            self.put(row + 0x10, "Q", meta)
            self.put(meta + 0x5C, "IQ", 2 if not index else 1, TAGS + index * 8)
            self.vm.mem_write(row + 0x78, bytes([0x44 + index]) * 0x84)
        self.put(COMP + 0x2E8, "I", 3)
        self.put(FLAGS + 0x680, "I", 3)
        self.vm.reg_write(UC_X86_REG_GS_BASE, MEM + 0x16000)
        self.put(MEM + 0x16058, "Q", MEM + 0x16100)
        self.put(MEM + 0x16100, "Q", MEM + 0x17000)
        self.put(MEM + 0x17008, "B", 1)
        self.map(0x06E08B2C, 4)
        # Fitted parts including Tempesta body, rims sentinel, livery, sound,
        # light pattern, roof bar, and an existing engine customization sentinel.
        parts = (0x5CB36189, 0x1234, 0x37691CAD, 0xE98F6CA0, 0xECEABCD5, 0x5D95D924, 0x1235)
        self.put(COMP + 0x304, "IQ", len(parts), ITEMS)
        for i, part in enumerate(parts):
            ptr = ITEMS + 0x100 + i * 0x80
            self.put(ITEMS + 8 * i, "Q", ptr)
            self.put(ptr + 0x20, "I", part)

    def map(self, rva, size):
        for page in range(rva & ~4095, rva + size, 4096):
            if page not in self.pages:
                self.vm.mem_map(page, 4096)
                self.pages.add(page)

    def put(self, addr, fmt, *values):
        self.vm.mem_write(addr, struct.pack("<" + fmt, *values))

    def data(self, addr, count):
        return bytes(self.vm.mem_read(addr, count))

    def u32(self, addr):
        return struct.unpack("<I", self.data(addr, 4))[0]

    def callback(self, vm, rva, size, _):
        if rva in self.helpers:
            args = [vm.reg_read(reg) for reg in (UC_X86_REG_RCX, UC_X86_REG_RDX, UC_X86_REG_R8)]
            vm.reg_write(UC_X86_REG_RAX, self.helpers[rva](*args))

    def call(self, rva, rcx, rdx=0, r8=0, r9=0, stop=END, limit=10000):
        self.put(STACK, "Q", END)
        self.vm.reg_write(UC_X86_REG_RSP, STACK)
        self.vm.reg_write(UC_X86_REG_RCX, rcx)
        self.vm.reg_write(UC_X86_REG_RDX, rdx)
        self.vm.reg_write(UC_X86_REG_R8, r8)
        self.vm.reg_write(UC_X86_REG_R9, r9)
        self.vm.reg_write(UC_X86_REG_RAX, 0)
        try:
            self.vm.emu_start(rva, stop, count=limit)
        except Exception as e:
            raise RuntimeError(
                f"gameplay fixture stopped at {self.vm.reg_read(UC_X86_REG_RIP):#x}"
            ) from e
        assert self.vm.reg_read(UC_X86_REG_RIP) == stop
        return self.vm.reg_read(UC_X86_REG_RAX) & 0xFFFFFFFF

    def definitions(self, base, entries):
        for i, (part, slot) in enumerate(entries):
            item = base + 0x1000 + i * 0x100
            meta = item + 0x80
            self.put(base + 8 * i, "Q", item)
            self.put(item + 0x10, "Q", meta)
            self.put(item + 0x19, "B", 1)
            self.put(item + 0x20, "I", part)
            self.put(meta + 0xC, "I", slot)
            self.put(meta + 0x40, "B", 1)

    def list_for(self, slot=0, filtered=False):
        self.put(OUT, "IIQ", 128, 0, OUT + 0x100)
        if not slot:
            self.call(0x03816DB0, ID, OUT)
        elif not filtered:
            self.call(0x03817190, ID, slot, OUT)
        else:
            self.put(OUT + 0x800, "IIQ", 1, 1, OUT + 0x820)
            self.put(OUT + 0x820, "I", 0)
            self.call(0x03817A10, ID, slot, OUT + 0x800, OUT)
            items = struct.unpack(
                "<" + "Q" * self.u32(OUT + 4), self.data(OUT + 0x100, self.u32(OUT + 4) * 8)
            )
            return [self.u32(p + 0x20) for p in items]
        return [self.u32(OUT + 0x100 + 4 * i) for i in range(self.u32(OUT + 4))]


class GameplayChecks(unittest.TestCase):
    def setUp(self):
        self.fx = GameFixture()

    def test_build_and_kit_entry_points(self):
        self.assertEqual(PE.FILE_HEADER.TimeDateStamp, 0x6AF783D4)
        self.assertEqual(PE.OPTIONAL_HEADER.SizeOfImage, 0x0B06D000)
        self.assertEqual(rel32(0x003306A6), KIT_SET)
        self.assertEqual(rel32(0x03815EF5), KIT_SET)
        # Part removal and addition live later in the *preset* function.
        self.assertEqual(rel32(0x03815F8F), 0x03D1E200)
        self.assertEqual(rel32(0x03815FE9), 0x03D1E560)
        self.assertEqual(rel32(0x03D1E557, 0xE9), 0x03D1E560)
        self.assertEqual(rel32(0x04A7E3C1), 0x04ABE000)
        self.assertEqual(rel32(0x04AB354F), 0x04E68150)

    def test_all_ten_shop_and_name_call_sites(self):
        for module, expected in [("shop_filter", 5), ("names", 9)]:
            source = (ROOT / "src" / (module + ".rs")).read_text(encoding="utf-8")
            sites = re.findall(r"call_rva: (0x\w+),\s+original_rva: (0x\w+)", source)
            self.assertEqual(len(sites), 5)
            for loc, target in sites:
                self.assertEqual(rel32(int(loc, 16)), int(target, 16))
            commands = dict(re.findall(r"const (\w+): u64 = (0x\w+);", source))
            handlers = source.split("const HANDLERS:")[1].split("];")[0]
            pairs = re.findall(r"\((\w+), (0x\w+)\)", handlers)
            self.assertEqual(len(pairs), expected)
            for symbol, rva in pairs:
                hash_id = int(commands.get(symbol, symbol), 16)
                self.assertIn(struct.pack("<Q", hash_id), PE.get_data(int(rva, 16), 160), symbol)
        # Stock converter checks the vehicle data type then copies f0C,
        # f10 and f14 inside the first 32 bytes and f28 at +30 separately.
        self.assertEqual(PE.get_data(0x019AC251, 4), struct.pack("<I", 0xDD245B9C))
        self.assertEqual(PE.get_data(0x019AC3C5, 10).hex(), "c5fc104608c5fc114308")
        self.assertEqual(PE.get_data(0x019AC3D7, 6).hex(), "8b4e30894b30")

    def test_base_catalog_and_localized_vehicle_references(self):
        with (ROOT / ".build/vehicles.tsv").open(encoding="utf-8") as file:
            rows = {r["hash"]: r for r in csv.DictReader(file, delimiter="\t")}
        self.assertEqual(rows["30261540"]["item"], "VEHICLESPEC_TEMPESTA_BASE_SPEC_ITEM")
        self.assertEqual(rows["170DEDA6"]["item"], "VEHICLESPEC_TEMPESTA_POLICE_SPEC")
        self.assertEqual(rows["30261540"]["buy_price"], "550000")
        self.assertFalse(rows["170DEDA6"]["buy_price"])
        labels = (ROOT / ".build/texts.tsv").read_text(encoding="utf-8").splitlines()
        for key in ("1A685B97", "57A501E7", "F7377A50"):
            self.assertIn(key + "\tTempesta valente", labels)

    def test_all_runtime_guards_match_executable(self):
        source = (ROOT / "src/vehicle_api.rs").read_text(encoding="utf-8")
        addresses = dict(re.findall(r"const (\w+): usize = (0x\w+);", source))
        guards = re.findall(r'\(\s*(\w+),\s*(b".*?")\s*,?\s*\)', source)
        self.assertEqual(len(guards), 32)
        for symbol, source_bytes in guards:
            address = int(addresses.get(symbol, symbol), 16)
            expected = ast.literal_eval(source_bytes)
            self.assertEqual(PE.get_data(address, len(expected)), expected, symbol)
        sources = "\n".join(p.read_text(encoding="utf-8") for p in (ROOT / "src").glob("*.rs"))
        commands = dict(re.findall(r"const (\w+): u64 = (0x\w+);", sources))
        pairs = re.findall(
            r"\((?:\w+::)?(\w+), (0x\w+)\)", source.split("const COMMANDS:")[1].split("];")[0]
        )
        self.assertEqual(len(pairs), 9)
        for name, addr in pairs:
            self.assertIn(
                struct.pack("<Q", int(commands[name], 16)), PE.get_data(int(addr, 16), 160), name
            )
        self.assertIn(
            struct.pack("<Q", int(commands["ITEM_SLOT"], 16)), PE.get_data(0x04A86C40, 128)
        )
        self.assertEqual(rel32(0x04A86C63), 0x04AAADF0)
        self.assertIn(
            struct.pack("<Q", int(commands["ADD_ITEM"], 16)), PE.get_data(0x04A7E390, 128)
        )
        self.assertNotEqual(int(commands["ADD_ITEM"], 16), 0xBAF45734DD937C4E)
        self.assertEqual(rel32(0x04AA53A4, 0xE9), 0x03D1E200)

    def test_material_request_retains_kit_and_parts_and_reaches_stock_builder(self):
        f = self.fx
        for rva, size in [(0x00676490, 0x3E), (0x00300240, 0x114), (0x01A1FEC0, 0x12)]:
            f.map(rva, size)
            f.vm.mem_write(rva, PE.get_data(rva, size))
        self.assertEqual(rel32(0x00C93899), 0x00676490)
        self.assertEqual(rel32(0x01A1FEB1, 0xE9), 0x00676490)
        self.assertEqual(rel32(0x051C39DC), 0x00300240)
        self.assertEqual(rel32(0x0030028D), 0x0082C960)
        self.assertEqual(rel32(0x0082C964, 0xE9), 0x0082C970)
        self.assertEqual(rel32(0x0082CC0B), 0x05516C80)
        self.assertEqual(rel32(0x05516D4F), 0x013F5860)
        f.put(COMP + 0x2E0, "I", BASE)
        f.put(COMP + 0x4E9, "B", 0x80)
        parts = f.data(ITEMS, 0x1000)
        before = bytearray(f.data(COMP, 0x600))
        self.assertEqual(f.call(0x00300240, COMP), 0)
        f.call(0x00676490, VEH)
        before[0x4E9] |= 0x20
        self.assertEqual(f.data(COMP, 0x600), before)
        self.assertEqual(f.events, [("refresh", COMP)])
        self.assertEqual(f.data(ITEMS, 0x1000), parts)
        f.call(0x00300240, COMP, stop=0x0030028D)
        self.assertEqual(f.vm.reg_read(UC_X86_REG_RCX), COMP + 0x10)
        self.assertEqual(f.vm.reg_read(UC_X86_REG_RDX), VEH)

    def test_all_126_valiant_parts_and_live_slot_queries(self):
        f = self.fx
        parts = valiant_parts()
        self.assertEqual(len(set(parts)), 126)
        self.assertIn(0xF9B66459, parts)
        self.assertEqual(len(set(LIVE_SLOTS.values())), 124)
        self.assertTrue(set(LIVE_SLOTS) <= set(parts))
        f.definitions(ALL_PARTS, [(p, LIVE_SLOTS.get(p, 0x9000 + i)) for i, p in enumerate(parts)])
        f.put(COMP + 0x304, "IQ", len(parts), ALL_PARTS)
        original = f.data(ALL_PARTS, 0x10000)
        for spec in (POLICE, BASE, BASE, POLICE):
            f.call(KIT_SET, COMP, spec)
            self.assertEqual(f.call(0x04AB3520, HANDLE), spec)
            self.assertEqual(f.call(0x04AAE1A0, HANDLE, 1), 0xC88C943D)
            for item, slot in LIVE_SLOTS.items():
                self.assertEqual(f.call(0x04AB35E0, HANDLE, slot), item)
            self.assertEqual(f.call(0x04AB35E0, HANDLE, 0xFFFFFFFF), 0)
            self.assertEqual(f.data(ALL_PARTS, 0x10000), original)
            self.assertEqual(f.data(COMP + 0x304, 12), struct.pack("<IQ", len(parts), ALL_PARTS))

    def test_delivery_sync_resolves_only_matching_record_and_fits_32_bytes(self):
        f = self.fx
        self.assertEqual(rel32(0x04465647), 0x0447B0C0)
        self.assertIn(struct.pack("<Q", 0x9C2D28FB1F9C1F71), PE.get_data(0x04465620, 128))
        f.put(SYNC + 0x20, "QQ", 1 << 32 | 2, 3 << 32 | 4)
        f.vm.mem_write(SYNC_OUT, b"\xab" * 64)
        self.assertEqual(f.call(0x0447B0C0, 55, SYNC_OUT) & 255, 1)
        self.assertEqual(f.data(SYNC_OUT, 25), struct.pack("<IIIIQB", 1, 2, 3, 4, 0xABC, 1))
        self.assertEqual(f.data(SYNC_OUT + 25, 39), b"\xab" * 39)
        f.sync_present = False
        f.vm.mem_write(SYNC_OUT, bytes(32))
        self.assertEqual(f.call(0x0447B0C0, 55, SYNC_OUT) & 255, 0)
        self.assertEqual(f.data(SYNC_OUT, 32), bytes(32))

    def test_front_bumper_and_tint_part_ids(self):
        data = (ROOT / "registry/vehicle_parts.txt").read_text(encoding="utf-8")
        for item, name in zip(
            CANARDS, ("Angled Canards", "Bolt-on Canards", "Angular Double Canards")
        ):
            self.assertIn(f"P|{item:08X}|{name}\n", data)
        for idx, item in enumerate(TINTS, 1):
            self.assertIn(f"P|{item:08X}|Window Tint F Window {idx}\n", data)

    def test_all_body_ids_match_asset_names_and_kerosene_registry(self):
        data = (ROOT / "registry/vehicle_parts.txt").read_text(encoding="utf-8")
        known = {int(key, 16) for key in re.findall(r"^P\|([A-Fa-f0-9]+)\|", data, re.MULTILINE)}
        rows = option_rows()
        self.assertEqual(len(rows), 36)
        ids = {key for key, _ in rows}
        self.assertEqual(len(ids), 36)
        self.assertTrue(ids <= known)
        self.assertTrue(ids.isdisjoint(valiant_parts()))
        for key, name in rows:
            self.assertEqual(part_id(name), key, name)
            self.assertNotIn("livery", name)

    def test_body_catalog_and_each_independent_add_on_the_valiant(self):
        # Use the real IDs, with synthetic slot families separate from the
        # Valiant's equipment. The live catalog diagnostic reports overlap.
        f = self.fx
        parts = valiant_parts()
        original = [(p, LIVE_SLOTS.get(p, 0x9000 + i)) for i, p in enumerate(parts)]
        offers = []
        groups = {}
        for part, name in option_rows():
            family = re.split(r"_(?:histr|offr|retro|\d+)(?:_|$)", name)[0]
            slot = groups.setdefault(family, 0xD000 + len(groups))
            offers.append((part, slot))
        self.assertEqual(len(offers), 36)
        f.definitions(ALL_PARTS, original)
        f.definitions(OFFERS, offers)
        f.put(COMP + 0x304, "IQ", len(original), ALL_PARTS)
        f.put(DB + 0x36C, "IQ", len(offers), OFFERS)
        f.put(COMP + 0x288, "QQ", ADD, REMOVE)
        defs = [ALL_PARTS + 0x1000 + i * 0x100 for i in range(len(original))]
        defs.extend(OFFERS + 0x1000 + i * 0x100 for i in range(len(offers)))
        f.put(0x0AB83EB8, "Q", DB + 0x600)
        f.put(DB + 0x614, "IQ", len(defs), DB + 0x700)
        for i, ptr in enumerate(defs):
            f.put(DB + 0x700 + 4 * i, "I", ptr - DB)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(f.list_for(), list(groups.values()))
        for slot in groups.values():
            ids = [p for p, s in offers if s == slot]
            self.assertEqual(f.list_for(slot), ids)
            self.assertEqual(f.list_for(slot, filtered=True), ids)
        for part, slot in offers:
            for addr in [ADD, REMOVE]:
                f.put(addr, "QII", VEH, 256, 0)
            self.assertEqual(f.call(0x04AAADF0, part), slot)
            f.call(0x04ABE000, HANDLE, part)
            self.assertEqual(f.u32(ADD + 12), 1)
            ptr = struct.unpack("<Q", f.data(ADD + 16, 8))[0]
            self.assertEqual(f.u32(ptr + 0x20), part)
            self.assertEqual(f.u32(REMOVE + 12), 0)
            self.assertFalse(f.allocated)
        self.assertEqual(f.call(0x04AB3520, HANDLE), BASE)
        self.assertEqual(f.call(0x04AA8490, HANDLE) & 255, 1)

    def test_base_catalog_probe_enumeration_and_buffer_ownership(self):
        f = self.fx
        offers = [(p, BUMPER) for p in CANARDS] + [(p, FRONT_TINT) for p in TINTS]
        f.definitions(OFFERS, offers)
        f.put(DB + 0x36C, "IQ", len(offers), OFFERS)
        f.put(0x0AB83EB8, "Q", DB + 0x600)
        f.put(DB + 0x614, "IQ", len(offers), DB + 0x700)
        for i in range(len(offers)):
            f.put(DB + 0x700 + 4 * i, "I", OFFERS + 0x1000 + i * 0x100 - DB)
        # A registered car can use a model label rather than a shop item
        # label. Test the live stock reader with both possibilities.
        f.put(META + 0xC, "I", 0x1044926F)
        f.put(META + 0x20C, "I", 0x30261540)
        self.assertEqual(f.call(0x04AAA8C0, HANDLE), 0x1044926F)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(f.call(0x04AAA8C0, HANDLE), 0x30261540)
        for slot, ids in ((BUMPER, CANARDS), (FRONT_TINT, TINTS)):
            key = f.call(0x04AAADF0, ids[0])
            self.assertEqual(key, slot)
            f.vm.mem_write(OUT, bytes(32))
            f.call(0x03817190, ID, key, OUT)
            capacity, count, data = struct.unpack("<IIQ", f.data(OUT, 16))
            self.assertEqual(count, 3)
            self.assertGreaterEqual(capacity, count)
            self.assertEqual(f.allocated, {data})
            self.assertEqual(struct.unpack("<III", f.data(data, 12)), ids)
            f.call(0x04D9C130, data)
            self.assertFalse(f.allocated)
        self.assertEqual(f.call(0x04AAADF0, 0xDEADBEEF), 0xFFFFFFFF)

    def test_wheel_and_siren_constants_match_item_catalog(self):
        numbers, array = wheel_defs()
        self.assertEqual(REFERENCE["build"], "1.0.2.1")
        self.assertEqual(numbers["RIMS"], RIMS)
        self.assertEqual(numbers["RIMS"], LIVE_SLOTS[0x3074256E])
        self.assertEqual(numbers["TYRES"], LIVE_SLOTS[0x56544852])
        self.assertEqual(numbers["ROOFBAR"], LIVE_SLOTS[numbers["VALIANT_BAR"]])
        self.assertEqual(numbers["LAYOUT"], int(REFERENCE["layout_slot"], 16))
        self.assertEqual(numbers["FULL_COLOUR"], int(REFERENCE["layout_id"], 16))
        self.assertEqual(len(set(array("FACTORY"))), 14)
        self.assertEqual([LIVE_SLOTS[p] for p in array("FACTORY")], array("SLOTS"))
        self.assertEqual(len(set(array("SURFACES"))), 18)
        self.assertEqual(array("COLOURED"), list(SURFACE_SLOTS))
        self.assertEqual(array("SURFACES"), list(SURFACE_SLOTS.values()))
        self.assertEqual(REFERENCE["layout_trait"], 27)
        with_detail, phantom = (
            {int(k, 16): int(v, 16) for k, v in REFERENCE["colourways"][key].items()}
            for key in ("13D99286", "4706AD47")
        )
        self.assertEqual(with_detail[numbers["COLOUR_DETAIL"]], array("SURFACES")[7])
        self.assertEqual(set(with_detail.values()), {*array("SLOTS")[5:11], array("SURFACES")[7]})
        self.assertEqual(list(phantom.values()), array("SLOTS")[8:])
        self.assertEqual(list(phantom)[:3], array("FACTORY")[8:11])
        self.assertFalse(set(LIVE_SLOTS.values()) & set(SURFACE_SLOTS.values()))
        self.assertNotIn(0x975AC445, array("SLOTS"))
        self.assertNotIn(0x253270AB, (numbers["ROOFBAR"], *array("SLOTS")))

    def test_empty_slot_recovery_queues_no_removals(self):
        # Exercise the actual fit path for each independently fitted definition.
        # Preset expansion and rendering are separate from this test.
        f = self.fx
        _, array = wheel_defs()
        missing = [*array("FACTORY"), *SURFACE_SLOTS, 0x37691CAD, 0xE98F6CA0, 0x5D95D924]
        slots = {**LIVE_SLOTS, **SURFACE_SLOTS}
        parts = [p for p in valiant_parts() if p not in missing]
        f.definitions(ALL_PARTS, [(p, LIVE_SLOTS.get(p, 0x9000 + i)) for i, p in enumerate(parts)])
        f.put(COMP + 0x304, "IQ", len(parts), ALL_PARTS)
        f.definitions(OFFERS, [(p, slots[p]) for p in missing])
        f.put(COMP + 0x288, "QQ", ADD, REMOVE)
        for addr in [ADD, REMOVE]:
            f.put(addr, "QII", VEH, 256, 0)
        f.put(0x0AB83EB8, "Q", DB + 0x600)
        f.put(DB + 0x614, "IQ", len(missing), DB + 0x700)
        for i in range(len(missing)):
            f.put(DB + 0x700 + 4 * i, "I", OFFERS + 0x1000 + i * 0x100 - DB)
        f.call(KIT_SET, COMP, BASE)
        self.assertFalse(f.u32(ADD + 12) or f.u32(REMOVE + 12))
        for i, part in enumerate(missing):
            slot = f.call(0x04AAADF0, part)
            self.assertEqual(slot, slots[part])
            self.assertEqual(f.call(0x04AB35E0, HANDLE, slot), 0)
            f.call(0x04ABE000, HANDLE, part)
            self.assertEqual(f.u32(ADD + 12), i + 1)
            ptr = struct.unpack("<Q", f.data(ADD + 16 + 8 * i, 8))[0]
            self.assertEqual(f.u32(ptr + 0x20), part)
            self.assertEqual(f.u32(REMOVE + 12), 0)
        self.assertFalse(f.allocated)

    def test_fit_colour_layout_expands_to_individual_surfaces(self):
        # A layout entry has one trait of type 27. Use the actual game's
        # trait reader and recursive part expansion with a synthetic list
        # containing the child IDs of this build's Color fill item.
        f = self.fx
        layout = int(REFERENCE["layout_id"], 16)
        offers = [(layout, int(REFERENCE["layout_slot"], 16)), *SURFACE_SLOTS.items()]
        f.definitions(OFFERS, offers)
        parts = valiant_parts()
        f.definitions(ALL_PARTS, [(p, LIVE_SLOTS.get(p, 0x9000 + i)) for i, p in enumerate(parts)])
        f.put(COMP + 0x304, "IQ", len(parts), ALL_PARTS)
        f.put(COMP + 0x288, "QQ", ADD, REMOVE)
        for addr in [ADD, REMOVE]:
            f.put(addr, "QII", VEH, 256, 0)
        f.put(0x0AB83EB8, "Q", DB + 0x600)
        f.put(DB + 0x614, "IQ", len(offers), DB + 0x700)
        for i in range(len(offers)):
            f.put(DB + 0x700 + 4 * i, "I", OFFERS + 0x1000 + i * 0x100 - DB)
        # Model only type identity. All traversal, queueing and slot
        # conflict resolution still execute the original gameplay code.
        table = 0x063E2020
        f.map(table, 24)
        reader = struct.unpack("<Q", PE.get_data(table + 16, 8))[0] - PE.OPTIONAL_HEADER.ImageBase
        self.assertEqual(reader, 0x04E683C0)
        f.put(table + 16, "Q", reader)
        type_check = 0x0D000010
        f.vm.mem_write(type_check, b"\xc3")
        f.helpers[type_check] = lambda obj, kind, _: int(obj == OUT + 0x80 and kind == 0x0DE1ABC9)
        parent = OFFERS + 0x1000
        f.put(parent + 0x2C, "IQ", 1, OUT)
        f.put(parent + 0x50, "QI", OUT + 8, 1 << 27)
        f.put(OUT, "QI", OUT + 0x20, 27)
        f.put(OUT + 0x30, "Q", OUT + 0x80)
        f.put(OUT + 0x80, "Q", OUT + 0xC0)
        f.put(OUT + 0xC0, "Q", type_check)
        f.put(OUT + 0x90, "IIQ", 18, 18, OUT + 0x100)
        f.put(OUT + 0x100, "18I", *SURFACE_SLOTS)
        f.call(KIT_SET, COMP, BASE)
        original = f.data(ALL_PARTS, 0x10000)
        f.call(0x04ABE000, HANDLE, layout, limit=200000)
        self.assertEqual(f.u32(REMOVE + 12), 0)
        self.assertEqual(f.u32(ADD + 12), 18)
        queued = [
            f.u32(struct.unpack("<Q", f.data(ADD + 16 + 8 * i, 8))[0] + 0x20) for i in range(18)
        ]
        self.assertCountEqual(queued, SURFACE_SLOTS.keys())
        self.assertEqual(f.data(ALL_PARTS, 0x10000), original)
        self.assertFalse(f.allocated)

    def test_workshop_queues_only_selected_bumper_and_tint(self):
        # 126 real fitted part hashes. Synthetic association of a bodywork
        # item with the original bumper, and no secondary part dependencies.
        f = self.fx
        parts = valiant_parts()
        slots = {**LIVE_SLOTS, 0x2954C7E7: BUMPER}
        original = [(p, slots.get(p, 0x9000 + i)) for i, p in enumerate(parts)]
        offers = [(p, BUMPER) for p in CANARDS] + [(p, FRONT_TINT) for p in TINTS]
        f.definitions(ALL_PARTS, original)
        f.definitions(OFFERS, offers)
        f.put(COMP + 0x304, "IQ", len(parts), ALL_PARTS)
        f.put(DB + 0x36C, "IQ", len(offers), OFFERS)
        # Preallocate render queues and give the global catalog item rows.
        f.put(COMP + 0x288, "QQ", ADD, REMOVE)
        for addr in [ADD, REMOVE]:
            f.put(addr, "QII", VEH, 256, 0)
        defs = [ALL_PARTS + 0x1000 + i * 0x100 for i in range(len(original))]
        defs.extend(OFFERS + 0x1000 + i * 0x100 for i in range(len(offers)))
        f.put(0x0AB83EB8, "Q", DB + 0x600)
        f.put(DB + 0x614, "IQ", len(defs), DB + 0x700)
        for i, ptr in enumerate(defs):
            f.put(DB + 0x700 + 4 * i, "I", ptr - DB)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(f.list_for(BUMPER, filtered=True), list(CANARDS))
        self.assertEqual(f.list_for(FRONT_TINT, filtered=True), list(TINTS))
        for part in (CANARDS[2], TINTS[2]):
            f.call(0x04ABE000, HANDLE, part)

        # Test the actual add/remove path up to notification of the renderer.
        # The renderer isn't running and we make no claim about pixels here.
        def queued(addr):
            return [
                f.u32(struct.unpack("<Q", f.data(addr + 16 + 8 * i, 8))[0] + 0x20)
                for i in range(f.u32(addr + 12))
            ]

        self.assertEqual(queued(ADD), [CANARDS[2], TINTS[2]])
        self.assertEqual(queued(REMOVE), [0x2954C7E7, 0x3D6B5B2B])
        self.assertEqual(f.events.count(("refresh", COMP)), 4)
        self.assertFalse(f.allocated)
        self.assertEqual(f.u32(COMP + 0x4E9) & 2, 2)
        self.assertEqual(f.call(0x04AAE1A0, HANDLE, 1), 0xC88C943D)
        self.assertEqual(f.call(0x04AAE1A0, HANDLE, 0), 0)

    def test_stock_slot_and_both_item_enumerators_follow_actual_kit(self):
        # Purposefully different miniature catalogs. The item IDs here are
        # sentinels. Both raw and filtered enumeration are actual game code.
        f = self.fx
        police = [(10, RIMS)]
        base = [(21, RIMS), (22, BUMPER), (23, BUMPER), (24, FRONT_TINT)]
        f.definitions(OFFERS, police)
        f.definitions(OFFERS + 0x3000, base)
        f.put(DB + 0x16C, "IQ", len(police), OFFERS)
        f.put(DB + 0x36C, "IQ", len(base), OFFERS + 0x3000)
        for spec, expected in ((POLICE, police), (BASE, base), (POLICE, police)):
            f.call(KIT_SET, COMP, spec)
            self.assertEqual(f.list_for(), list(dict.fromkeys(slot for _, slot in expected)))
            for slot in (RIMS, BUMPER, FRONT_TINT):
                items = [p for p, s in expected if s == slot]
                self.assertEqual(f.list_for(slot), items)
                self.assertEqual(f.list_for(slot, filtered=True), items)

    def test_kit_switch_preserves_parts_and_preset(self):
        f = self.fx
        before = (f.data(COMP + 0x304, 12), f.data(ITEMS, 0x1000))
        self.assertEqual(f.call(0x04AB3520, HANDLE), POLICE)
        self.assertEqual(f.call(0x04AA8490, HANDLE) & 255, 1)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(f.call(0x04AB3520, HANDLE), BASE)
        self.assertEqual(f.u32(COMP + 0x2E4), 0xC88C943D)
        self.assertEqual(f.data(COMP + 0x3D0, 0x84), bytes([0x45]) * 0x84)
        self.assertEqual(f.events, [("properties", DB + 0x378), ("metadata", META + 0x268)])
        self.assertEqual(before, (f.data(COMP + 0x304, 12), f.data(ITEMS, 0x1000)))
        self.assertEqual(f.u32(FLAGS + 0x680), 7)  # previous tags are merged, not reset
        self.assertEqual(f.call(0x04AA8490, HANDLE) & 255, 1)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(len(f.events), 2)
        f.call(KIT_SET, COMP, POLICE)
        self.assertEqual(f.call(0x04AB3520, HANDLE), POLICE)
        self.assertEqual(before, (f.data(COMP + 0x304, 12), f.data(ITEMS, 0x1000)))

    def test_unknown_kit_and_unavailable_record_do_nothing(self):
        f = self.fx
        original = f.data(COMP, 0x800)
        f.call(KIT_SET, COMP, 0xFFFFFFFF)
        f.put(DB + 0x319, "B", 0)
        f.call(KIT_SET, COMP, BASE)
        self.assertEqual(f.data(COMP, 0x800), original)
        self.assertFalse(f.events)

    def test_vehicle_only_wanted_switch(self):
        f = self.fx
        f.put(LAW_DATA + 0xE0, "I", 0x88)
        self.assertEqual(f.call(0x04AA6DE0, HANDLE) & 255, 1)
        # With influence still enabled, both checks reach their normal
        # detection branch. Stop before calling other (unmapped) AI systems.
        f.call(0x03016130, VEH, stop=0x03016162)
        f.call(0x030190D1, ID, stop=0x030190EF)
        f.call(0x0213B5B0, HANDLE, 0)
        self.assertEqual(f.u32(LAW_DATA + 0xE0), 0xC8)
        f.call(0x03C1C010, HANDLE, 0)
        self.assertEqual(f.u32(LAW_DATA + 0xE0), 0xCC)
        f.call(0x04A9CFF0, HANDLE, 0)
        self.assertEqual(f.u32(LAW_DATA + 0xE0), 0xC4)
        self.assertEqual(f.call(0x04AA6DE0, HANDLE) & 255, 0)
        # The actual vehicle detection predicate takes its early-out.
        self.assertEqual(f.call(0x03016130, VEH) & 255, 0)
        self.assertEqual(f.call(0x030190D1, ID, stop=0x03019281) & 255, 0)
        f.call(0x0213B5B0, HANDLE, 1)
        self.assertEqual(f.u32(LAW_DATA + 0xE0), 0x84)

    def crime(self, change=None):
        """Run the crime object built by theft_rule.rs through the real reader."""
        f = self.fx
        ped, obj, out = MEM + 0x18000, MEM + 0x19008, MEM + 0x1A000
        text = (ROOT / "verify/crime_report.hex").read_text(encoding="ascii")
        data = bytearray.fromhex(text)
        self.assertEqual(len(data), 0xA0)
        if change:
            data[8 + change[0]] = change[1]
        f.vm.mem_write(obj, bytes(data))
        f.vm.mem_write(out, bytes(0x180))
        f.put(ped + 0x30, "B", 3)  # entity type: ped
        f.put(out + 0x100, "I", 0x1FFFF)
        seen = []

        def handle(ptr, *_):
            seen.append(struct.unpack("<QQ", f.data(ptr, 16)))
            return ped

        def criminal(ref, entity, _):
            self.assertEqual((ref, entity), (out + 0xF0, ped))
            f.put(ref + 0x10, "I", 0x55)
            return 0

        for rva, size in ((0x05BB2D70, 0x42B), (0x05BB31C0, 0x2F), (0x05BB31F0, 0x2F),
                          (0x05BB3220, 0x2F), (0x05BB3290, 0x5E), (0x03014D70, 0xE3)):
            f.map(rva, size)
            f.vm.mem_write(rva, PE.get_data(rva, size))
        nothing = lambda *_: 0
        for rva, cb in ((0x00350170, handle), (0x019BAC20, criminal), (0x0131B190, nothing),
                        (0x05BB31A0, nothing), (0x04DC3790, nothing), (0x04FD5630, nothing),
                        (0x05BB3250, nothing), (0x00886720, nothing), (0x04DE7C70, nothing)):
            f.map(rva, 1)
            f.vm.mem_write(rva, b"\xc3")
            f.helpers[rva] = cb
        f.call(0x05BB2D70, out, obj + 8)
        return out, seen

    def test_theft_report_reaches_the_player_with_points_at_once(self):
        f = self.fx
        out, seen = self.crime()
        # One entity only: the player as the criminal, no victim or witness.
        self.assertEqual(seen, [(6, 19)])
        self.assertEqual(f.u32(out + 0x100), 0x55)
        self.assertEqual(f.u32(out + 0xC0), 0xF4757C90)
        self.assertEqual(f.u32(out + 0x158) & 0xFFFF, 180)
        flags = f.u32(out + 0xE0)
        self.assertEqual(flags & 0x40, 0x40)
        self.assertEqual(flags & 8, 0)
        # The stock "apply now" test says yes, and without field 92 it would
        # keep waiting for a witness.
        self.assertEqual(f.call(0x03014D70, out) & 255, 1)
        f.put(out + 0xE0, "I", flags & ~0x40)
        f.put(out + 0x100, "I", 0x1FFFF)
        self.assertEqual(f.call(0x03014D70, out) & 255, 0)
        out, _ = self.crime(change=(0x92, 0))
        self.assertEqual(f.u32(out + 0xE0) & 0x40, 0)

    def test_theft_reaction_guards_match_executable(self):
        source = (ROOT / "src/vehicle_api.rs").read_text(encoding="utf-8")
        body = source.split("const REACTION_CODE", 1)[1].split("];", 1)[0]
        names = dict(re.findall(r"const (\w+): usize = (0x[0-9A-F]+);", source))
        rows = re.findall(r'\((\w+), b"((?:\\x[0-9a-f]{2})+)"\)', body)
        self.assertEqual(len(rows), 11)
        for where, text in rows:
            rva = int(names.get(where, where), 16)
            expected = bytes.fromhex(text.replace("\\x", ""))
            self.assertEqual(PE.get_data(rva, len(expected)), expected, where)
        # The mission flag address is what SET_MISSION_FLAG writes to.
        setter = PE.get_data(0x03E95DE0, 14)
        self.assertEqual(rel32(0x03E90E17), 0x03E95DE0)
        flag = int(names["MISSION_FLAG"], 16)
        self.assertEqual(0x03E95DE6 + struct.unpack("<i", setter[2:6])[0], flag)
        self.assertEqual(0x03E95DEE + struct.unpack("<i", setter[10:14])[0], flag)
        # The inventory list is the serial query's own first step.
        self.assertEqual(rel32(0x02B241FC), int(names["INVENTORY"], 16))
        commands = re.search(r"REACTION_COMMANDS[^=]*= \[(.*?)\];", source, re.S).group(1)
        hashes = dict(re.findall(r"const (\w+): u64 = (0x[0-9A-F]+);", source))
        pairs = re.findall(r"\((\w+), (0x[0-9A-F]+)\)", commands)
        self.assertEqual(len(pairs), 6)
        for name, rva in pairs:
            # Each handler contains its own command hash.
            hash_bytes = struct.pack("<Q", int(hashes[name], 16))
            self.assertIn(hash_bytes, PE.get_data(int(rva, 16), 0x80), name)

    def test_unowned_serial_is_not_found_and_writes_nothing(self):
        f = self.fx
        f.sync_present = False
        f.vm.mem_write(SYNC_OUT, b"\xA5" * 0x28)
        self.assertEqual(f.call(0x0447B0C0, 55, SYNC_OUT) & 255, 0)
        self.assertEqual(f.data(SYNC_OUT, 0x28), b"\xA5" * 0x28)


if __name__ == "__main__":
    unittest.main(verbosity=2)
