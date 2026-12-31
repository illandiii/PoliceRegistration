"""Stock siren input, traffic events and driver exclusions on synthetic cars.

The vehicle AI component (04E24670) and the access component (04EB3780) are
separate records here, as in the game. Both have a flag 67.

No live process is opened. Use the same offline dependencies as gameplay_checks.
"""

import ast
import re
import struct
import unittest

from gameplay_checks import (
    BASE,
    COMP,
    FLAGS,
    HANDLE,
    ID,
    KIT_SET,
    MEM,
    PE,
    ROOT,
    VEH,
    GameFixture,
    rel32,
)
from unicorn.x86_const import UC_X86_REG_R9, UC_X86_REG_RDI, UC_X86_REG_RSI

LIST = 0x0A1E8300
SIREN = MEM + 0x22000
AI = MEM + 0x24000
ACCESS = MEM + 0x2A000
MODEL = MEM + 0x28000
PAYLOAD = MEM + 0x29000
INPUT = 0x03822636
SWITCH = 0x019B8030
ADD = 0x019B8420
REMOVE = 0x019B8F10
CONTAINS = 0x04EB35F0
ACTIVE = 0x04AA6E70
GET = 0x05E8FE70
SET = 0x02146120
FILTER = 0x0513B820
CONFIG = 0x0AB760A0
ROAD = 0x04F85630


class Traffic(GameFixture):
    def __init__(self, delivered=False):
        super().__init__()
        if delivered:
            # A fresh delivery starts without the earlier police tags.
            # Select the base kit on this blank synthetic vehicle, matching
            # the observed kit=C26DB349 and police=false in the user's log.
            self.put(COMP + 0x2E8, "I", 0)
            self.put(FLAGS + 0x680, "I", 0)
            self.call(KIT_SET, COMP, BASE)
        self.pending = []
        self.dirty = []
        for rva, size in (
            (INPUT, 0x32),
            (0x0382272D, 0x38),
            (0x024E2BF0, 0x25),
            (SWITCH, 0xCA),
            (ADD, 0x50),
            (REMOVE, 0x50),
            (CONTAINS, 0x47),
            (0x02E520E0, 0x90),
            (ACTIVE, 0x4C),
            (0x051BA590, 7),
            (GET, 0x70),
            (SET, 0xBA),
            (FILTER, 0x60),
            (0x04E24610, 0x54),
            (ROAD, 0x1C),
            (0x04EB5740, 0x11),
            (0x04F57CA0, 0x1F),
        ):
            self.map(rva, size)
            self.vm.mem_write(rva, PE.get_data(rva, size))

        self.map(LIST, 0x40)
        self.map(CONFIG, 8)
        self.put(CONFIG, "Q", MODEL)
        self.put(MODEL + 0x440, "Q", MODEL)
        self.put(MODEL + 0x178, "Q", MODEL)
        self.put(LIST, "II", 4, 0)
        self.put(SIREN + 8, "Q", VEH | 2)
        self.put(AI + 8, "Q", VEH | 2)
        self.put(ACCESS + 8, "Q", VEH | 2)
        self.put(VEH + 0x20, "Q", MODEL)

        def queue(kind, request, _):
            assert kind == 4
            address, callback = struct.unpack("<QQ", self.data(request, 16))
            assert callback in (0x02E52130, 0x02E520E0)
            event = self.data(address, 12)
            assert struct.unpack_from("<Q", event)[0] == LIST
            self.pending.append((callback, event))
            return 0

        def update(component, state, on):
            assert component == SIREN and state == 3
            # Emulate only lamp hardware. Run the real before/after checks.
            self.put(SIREN + 0x60, "B", 8 if on else 0)
            return 0

        def dirty(manager, component, _):
            assert manager == MODEL and component == ACCESS
            self.dirty.append(component)
            return 0

        for rva, helper in (
            (0x002E5B80, queue),
            (0x019B8100, update),
            (0x01509770, lambda *_: int(bool(self.u32(SIREN + 0x60) & 0x38))),
            (0x04E929D0, lambda *_: MODEL),
            (0x04E9DBE0, lambda *_: SIREN),
            (0x007BA630, lambda *_: VEH),
            (0x014A1C90, lambda *_: 1),
            (0x000F7490, lambda *_: ACCESS),
            (0x04EB3780, lambda *_: ACCESS),
            (0x04E24670, lambda *_: AI),
            (0x04EC34B0, lambda *_: 0),
            (0x01495370, dirty),
        ):
            self.map(rva, 1)
            self.vm.mem_write(rva, b"\xc3")
            self.helpers[rva] = helper

    def flush(self):
        for callback, event in self.pending:
            self.vm.mem_write(PAYLOAD, event)
            self.call(callback, PAYLOAD)
        self.pending.clear()

    def listed(self, entity=ID):
        return bool(self.call(CONTAINS, entity) & 255)

    def toggle(self, second=False):
        self.vm.reg_write(UC_X86_REG_RSI, VEH)
        self.vm.reg_write(UC_X86_REG_RDI, SIREN)
        self.call(0x0382272D if second else INPUT, 0, stop=0x03822760 if second else 0x03822663)
        return self.vm.reg_read(UC_X86_REG_R9) & 255

    def blocked(self):
        # The traffic subsystem takes a snapshot of the AI component, then
        # tests the vehicle ID against the exclusion in that snapshot.
        self.call(0x04F57CA0, AI + 0x27D0, AI, stop=0x04F57CBF)
        return bool(self.call(FILTER, ID) & 255)


class TrafficChecks(unittest.TestCase):
    def test_build(self):
        src = (ROOT / "src/traffic_api.rs").read_text(encoding="utf-8")
        guards = re.findall(r'\(\s*(0x\w+),\s*(b".*?")\s*,?\s*\)', src)
        self.assertEqual(len(guards), 22)
        for loc, blob in guards:
            data = ast.literal_eval(blob)
            self.assertEqual(PE.get_data(int(loc, 16), len(data)), data, loc)
        for key, handler in (
            (0x2BD8340A7E0612F6, 0x04A8A7E0),
        ):
            self.assertIn(struct.pack("<Q", key), PE.get_data(handler, 128))
        self.assertEqual(rel32(0x019B80E3, 0xE9), ADD)
        self.assertEqual(rel32(0x019B80F4, 0xE9), REMOVE)
        self.assertEqual(rel32(0x019B809B), CONTAINS)
        self.assertEqual(rel32(0x0513B393), FILTER)
        self.assertEqual(rel32(0x04F579C2), 0x04F57CA0)

    def test_both_siren_inputs_and_base_kit(self):
        f = Traffic()
        self.assertEqual([f.toggle(), f.toggle(True)], [1, 1])
        f.call(KIT_SET, COMP, BASE)
        # A live kit switch only merges tags, so the existing car still yields.
        self.assertEqual([f.toggle(), f.toggle(True)], [1, 1])
        f = Traffic(delivered=True)
        self.assertEqual(f.call(0x04AA8490, HANDLE) & 255, 0)
        self.assertEqual([f.toggle(), f.toggle(True)], [0, 0])
        f.put(MODEL + 0x407, "B", 8)
        self.assertEqual([f.toggle(), f.toggle(True)], [1, 1])

    def test_base_lights_and_yield_have_separate_paths(self):
        f = Traffic(delivered=True)
        f.call(SWITCH, SIREN, 3, 1, f.toggle())
        self.assertTrue(f.call(ACTIVE, HANDLE) & 255)
        self.assertEqual(f.pending, [])
        self.assertFalse(f.listed())
        f.call(ADD, ID)
        self.assertFalse(f.listed())
        f.flush()
        self.assertTrue(f.listed())
        self.assertEqual(f.u32(COMP + 0x2E0), BASE)
        self.assertTrue(f.call(ACTIVE, HANDLE) & 255)
        f.call(SWITCH, SIREN, 3, 0, 0)
        f.flush()
        self.assertFalse(f.call(ACTIVE, HANDLE) & 255)
        self.assertFalse(f.listed())

    def test_stock_capacity_deduplication_and_other_cars(self):
        f = Traffic()
        for other in (ID + 1, ID, ID, ID + 2, ID + 3, ID + 4):
            f.call(ADD, other)
        f.flush()
        self.assertEqual(f.u32(LIST + 4), 4)
        self.assertFalse(f.listed(ID + 4))
        for _ in range(2):
            f.call(REMOVE, ID)
            f.flush()
        self.assertFalse(f.listed())
        self.assertEqual(f.u32(LIST + 4), 3)
        self.assertTrue(all(f.listed(ID + i) for i in [1, 2, 3]))

    def test_other_traffic_exclusions_are_preserved(self):
        f = Traffic(delivered=True)
        f.helpers[0x04EC34B0] = lambda *_: PAYLOAD
        self.assertFalse(f.call(GET, HANDLE, 67) & 255)
        for mask in [4, 8, 12, 0]:
            f.put(PAYLOAD + 0x1C, "I", mask)
            self.assertEqual(f.blocked(), bool(mask))
            self.assertEqual(f.u32(PAYLOAD + 0x1C), mask)

    def test_components_are_separate_in_the_game(self):
        # The map offsets of the two getters differ: 0x11 in the vehicle table
        # and 0x77 in the domain table. No synthetic data involved.
        ai = PE.get_data(0x04E24670, 0x50)
        self.assertIn(bytes.fromhex("83c111"), ai)
        for getter in (0x04EB3780, 0x000F7490):
            self.assertIn(bytes.fromhex("440fb64277"), PE.get_data(getter, 0x50))
        self.assertEqual(rel32(0x05E8FEB7), 0x04EB3780)
        self.assertEqual(rel32(0x02146167), 0x000F7490)
        self.assertEqual(rel32(0x04E24644), 0x04E24670)

    def test_access_flag_67_never_reaches_the_drivers(self):
        # What 0.17 cleared on every siren press, and why it changed nothing.
        f = Traffic(delivered=True)
        f.put(ACCESS + 0x10, "III", 0xAA55, 0x0F001234, 0xFFFF0028)
        before = f.data(AI + 0x10, 12)
        self.assertTrue(f.call(GET, HANDLE, 67) & 255)
        self.assertFalse(f.blocked())
        f.call(SET, HANDLE, 67, 0)
        self.assertFalse(f.call(GET, HANDLE, 67) & 255)
        self.assertFalse(f.blocked())
        self.assertEqual(f.data(AI + 0x10, 12), before)
        # The flag of the same number that drivers do read.
        f.put(AI + 0x18, "I", 8)
        self.assertTrue(f.blocked())
        self.assertFalse(f.call(GET, HANDLE, 67) & 255)

    def test_drivers_never_ask_for_a_police_source(self):
        # The list readers, their shared check and the yield behaviour. None
        # calls the police test, the model exception or the law tag query.
        police = {0x0506C670, 0x024E2C10, 0x04AA8490}
        readers = (
            (0x0513B330, 0x4DA),
            (0x0513AFD0, 0x335),
            (0x002F1690, 0xA3),
            (0x002F7630, 0x100),
            (0x014CA050, 0x593),
            (0x00271470, 0x8E7),
        )
        shared = 0
        for start, size in readers:
            code = PE.get_data(start, size)
            calls = {
                start + i + 5 + struct.unpack_from("<i", code, i + 1)[0]
                for i in range(size - 4)
                if code[i] == 0xE8
            }
            self.assertFalse(calls & police, hex(start))
            shared += 0x0513B330 in calls or 0x0513B310 in calls
        self.assertEqual(shared, 4)
        # The same scan does find the police test at the siren input.
        code = PE.get_data(INPUT, 0x32)
        at = code.index(b"\xe8")
        self.assertEqual(rel32(INPUT + at), 0x0506C670)

    def test_road_link(self):
        f = Traffic(delivered=True)
        link = AI + 0x27D0 + 0x650
        for first, last, on in ((0xFFFF, 0xFFFF, 0), (3, 0xFFFF, 0), (0xFFFF, 3, 0), (3, 4, 1)):
            f.put(link, "H", first)
            f.put(link + 8, "H", last)
            self.assertEqual(f.call(ROAD, ID), link)
            self.assertEqual(f.call(0x04EB5740, first, last) & 255, on)


if __name__ == "__main__":
    unittest.main()
