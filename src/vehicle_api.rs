//! Build-specific access to the stock spec selector and component getters.
//! All pointers live for one synchronous script-locked operation. No preset,
//! part removal, spawn, stream, or save functions are called here.
use crate::{
    names, shop_filter, tag_rule,
    valiant_rule::{compare_catalog, Owned, FRONT_TINTS, TEMPESTA_OPTIONS},
    wheels::{self, Area},
};
use alloc::{vec, vec::Vec};
use viper::{__private::rt::engine, commands::Args, hooks, Game, ScriptHandle};

const SET_SPEC: usize = 0x03D452C0;
const APPEARANCE: usize = 0x04E68150;
const VEHICLE_RECORD: usize = 0x04DB6340;
const LAW: usize = 0x04FC0920;
const ADD_ITEM: u64 = 0xF8D9720AB9633C40;
const ITEM_SLOT: u64 = 0xAC7E989CA0303B7A;
const ITEMS_FOR_SLOT: usize = 0x03817190;
const FREE_LIST: usize = 0x04D9C130;
const REQUEST_MATERIALS: usize = 0x00676490;
pub const INFLUENCE: u64 = 0x02AFE25D3E7BD0BF;
pub const WANTED: u64 = 0x61DEA2C9752A9062;
pub const IS_POLICE: u64 = 0x1A222320871FDED3;

const COMMANDS: [(u64, usize); 9] = [
    (shop_filter::KIT, 0x04A829C0),
    (shop_filter::VARIANT, 0x04A83D10),
    (names::PRESET, 0x04A85680),
    (crate::SLOT, 0x04A82780),
    (crate::STOLEN, 0x04A8A8A0),
    (crate::SET_STOLEN, 0x04A93AF0),
    (INFLUENCE, 0x04A93970),
    (WANTED, 0x03C1ABA0),
    (IS_POLICE, 0x04A89010),
];

// Both stock callers supply a component in RCX and a kit hash in EDX.
// Confirm the entry, store, parent lookup, getter and all ECS accessors.
const CODE: &[(usize, &[u8])] = &[
    (SET_SPEC, b"\x56\x57\x53\x48\x83\xec\x20\x39\x91\xe0\x02\x00\x00"),
    (0x003306A0, b"\x41\x8b\x17\x48\x89\xd9\xe8\x15\x4c\xa1\x03"),
    (0x03815EEF, b"\x41\x8b\x17\x4c\x89\xf1\xe8\xc6\xf3\x52\x00"),
    (0x03D453B7, b"\x48\x89\xce\x89\x81\xe0\x02\x00\x00\x4c\x89\xc9\xe8\x98\xb1\x1f\x02"),
    (0x03D453F4, b"\x48\x89\xc3\xe8\x44\x0f\x07\x01\x48\x81\xc6\xe8\x02\x00\x00"),
    (0x04AB3549, b"\x8b\x88\x9c\x00\x00\x00\xe8\xfc\x4b\x3b\x00\x8b\x80\xe0\x02\x00\x00"),
    (APPEARANCE, b"\x89\xc8\x25\x00\x00\x3e\x00\x3d\x00\x00\x04\x00\x75\x3a\x81\xe1\xff\xff\x01\x00\x0f\xaf\x0d\x79"),
    (VEHICLE_RECORD, b"\x89\xc8\x25\x00\x00\x3e\x00\x3d\x00\x00\x04\x00\x75\x3a\x81\xe1\xff\xff\x01\x00\x0f\xaf\x0d\x89"),
    (LAW, b"\xb8\x11\x05\x00\x00\x48\x8d\x15\x84\xea\xbf\x05\xc4\xe2\x78\xf7\xc1"),
    (0x04AA6E0F, b"\xe8\x0c\x9b\x51\x00\x48\x85\xc0\x74\x0d\x8a\x80\xe0\x00\x00\x00\x24"),
];

// Extra guards for the optional recovery and catalog paths. A changed
// list routine must never prevent the car-specific fixes from running.
const FIT_CODE: &[(usize, &[u8])] = &[
    (
        0x04ABE037,
        b"\x48\x89\xc1\x89\xf2\x48\x83\xc4\x30\x5e\xe9\x4a\x04\x26\xff",
    ),
    (
        0x03D1E54C,
        b"\x48\x89\xc2\x45\x31\xc0\x41\xb1\x01\x5f\x5e\xe9\x04\x00\x00\x00",
    ),
];

const CATALOG_CODE: &[(usize, &[u8])] = &[
    (ITEMS_FOR_SLOT, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53\x48\x83\xec\x48\x4c\x89\xc6\x89\xd7\xe8\xa6\x0f\x65\x01"),
    (0x038171C3, b"\x8b\x80\xe0\x02\x00\x00"),
    (FREE_LIST, b"\xe9\x1b\x00\x00\x00"),
    (0x04D9C150, b"\xe9\x5b\x79\x26\xfb"),
];

// Vehicle appearance invalidation. The same game routine is used after a
// visual change. The normal update job consumes the request on its own tick.
const MATERIAL_CODE: &[(usize, &[u8])] = &[
    (REQUEST_MATERIALS, b"\x48\x83\xec\x28\x48\x83\xe1\xf0\x8b\x89\x9c\x00\x00\x00\xe8\xad\x1c\x7f\x04\x48\x85\xc0\x74\x0c\x48\x89\xc1\x48\x83\xc4\x28\xe9\x0c\x00\x00\x00\x90\x48\x83\xc4\x28\xc3"),
    (0x006764C0, b"\x80\x89\xe9\x04\x00\x00\x20\x48\x8b\x01\x48\xff\x60\x20"),
    (0x00300249, b"\x48\x8b\x71\x08\x48\x83\xe6\xf0\x74\x0f\x80\x7e\x30\x02\x75\x09\xf6\x81\xe9\x04\x00\x00\x20"),
    (0x00300347, b"\x41\x80\xa6\xe9\x04\x00\x00\x9f"),
    (0x051C39CF, b"\xe8\x7c\x47\xca\xff\x48\x85\xc0\x74\x13\x48\x89\xc1\xe8\x5f\xc8\x13\xfb"),
];

#[repr(C)]
#[derive(Default)]
struct GameList {
    capacity: u32,
    count: u32,
    data: usize,
    reserved: [usize; 2],
}

pub(crate) fn signatures(base: usize, code: &[(usize, &[u8])]) -> bool {
    // SAFETY: VIper verifies the mapped executable and these constant RVAs
    // are all inside its executable section. A conflict disables this path.
    code.iter().all(|&(addr, bytes)| unsafe {
        core::slice::from_raw_parts((base + addr) as *const u8, bytes.len()) == bytes
    })
}

pub fn supported(g: &Game) -> bool {
    let base = hooks::game_base();
    if base == 0
        || hooks::game_size() != 0x0B06D000
        || COMMANDS
            .iter()
            .any(|&(cmd, rva)| g.command_handler(cmd) != Some(base + rva))
    {
        return false;
    }
    signatures(base, CODE)
}

// The police reaction in theft.rs. Checked apart from the Valiant features:
// a difference here turns only that reaction off.
pub const REPORT_CRIME: u64 = 0xF787567009FC7988;
pub const STAR_THRESHOLD: u64 = 0x708270F8E4E5C4CA;
pub const WANTED_SCORE: u64 = 0xB7E09B7422A029FE;
pub const WANTED_OFF: u64 = 0x607BEC74A4846816;
pub const IN_VEHICLE: u64 = 0xE2DA35F466854298;
const SET_MISSION_FLAG: u64 = 0x37A6A63FE57FA549;
const REACTION_COMMANDS: [(u64, usize); 6] = [
    (REPORT_CRIME, 0x03E8F370),
    (STAR_THRESHOLD, 0x03E88540),
    (WANTED_SCORE, 0x03E88620),
    (WANTED_OFF, 0x03E8C7E0),
    (IN_VEHICLE, 0x04BF5E90),
    (SET_MISSION_FLAG, 0x03E90DF0),
];
const INVENTORY: usize = 0x02B22440;
const MISSION_FLAG: usize = 0x09E40E38;
// Loaded with a story mission. A second sign next to the game's own flag.
const MISSION_CONTROLLER: u32 = 0xB63FE7D7;
const REACTION_CODE: &[(usize, &[u8])] = &[
    // The list lookup, called first by the serial query used in names.rs.
    (INVENTORY, b"\x41\x56\x56\x57\x53\x48\x83\xec\x28\x48\x8b\x05\xe8\x49\x03\x08\x48\x85\xc0\x74\x5e\x8b\x88\x9c"),
    (0x02B241F0, b"\x56\x57\x53\x48\x83\xec\x60\x48\x89\xd6\x89\xcf\xe8\x3f\xe2\xff\xff"),
    // SET_MISSION_FLAG stores its bool at MISSION_FLAG.
    (0x03E90E11, b"\x83\x38\x00\x0f\x95\xc1\xe8\xc4\x4f\x00\x00"),
    (0x03E95DE0, b"\x38\x0d\x52\xb0\xfa\x05\x74\x06\x88\x0d\x4a\xb0\xfa\x05\xc3"),
    // REPORT_CRIME: object + 8, ped, points, coordinates, points at once.
    (0x03E8F38E, b"\x48\x8b\x06\x48\x8b\x08\xe8\x27\xa8\x00\x00"),
    (0x03E99BC9, b"\x48\x8d\x7c\x24\x30\x48\x8d\x71\x08"),
    (0x05BB2DC0, b"\xc5\xf8\x10\x47\x24\x48\x8d\x4c\x24\x50"),
    (0x05BB2EC0, b"\x0f\xb7\x47\x74\x66\x85\xc0"),
    (0x05BB2ED4, b"\xc5\xf0\x57\xc9\xc5\xf8\x28\x47\x10"),
    (0x05BB2F93, b"\x80\xbf\x92\x00\x00\x00\x01\x0f\x85\x3d\x01\x00\x00\x48\x83\xc8\x40"),
    (0x03014D79, b"\xf6\x81\xe0\x00\x00\x00\x40\x40\xb6\x01"),
];

/// Everything the police reaction needs, plus the setters and law byte
/// already covered by supported().
pub fn reaction_supported(g: &Game) -> bool {
    let base = hooks::game_base();
    supported(g)
        && REACTION_COMMANDS
            .iter()
            .all(|&(cmd, rva)| g.command_handler(cmd) == Some(base + rva))
        && signatures(base, REACTION_CODE)
}

/// Whether the player's own item list exists. Without it the serial query
/// says "not found" for every vehicle. Call after reaction_supported().
pub fn inventory_ready(g: &Game) -> bool {
    shop_filter::under_script_lock(g, || {
        // SAFETY: () -> list or null, a read-only step of the stock query,
        // which holds the same script lock.
        let list: unsafe extern "C" fn() -> usize =
            unsafe { core::mem::transmute(hooks::game_base() + INVENTORY) };
        engine::plausible(unsafe { list() })
    })
    .unwrap_or(false)
}

/// The game's own on-mission flag, and whether the mission script is loaded.
/// Call after supported(); both users check the setter behind MISSION_FLAG.
pub fn mission_signs(g: &Game) -> Option<(bool, bool)> {
    let flag = read::<1>(hooks::game_base() + MISSION_FLAG)?[0] != 0;
    Some((flag, g.script(MISSION_CONTROLLER).is_some()))
}

/// Either sign counts. Used only by the police reaction to a theft.
pub fn on_mission(g: &Game) -> Option<bool> {
    mission_signs(g).map(|(flag, script)| flag || script)
}

/// The law byte of any vehicle type. Zero when the game has not needed the
/// component yet, exactly how the stock theft check treats that case. Call
/// after supported() and in the script lock.
pub fn law_bits_of(car: [u64; 2]) -> Option<u8> {
    let id = live_id(car)?;
    match unsafe { get(LAW, id) } {
        0 => Some(0),
        ptr if engine::plausible(ptr) => Some(read::<1>(ptr + 0xE0)?[0]),
        _ => None,
    }
}

/// Resolve the current generation, including when a driver has just left.
/// Only used during synchronous engine lookups in the script lock.
pub(crate) fn live_id(car: [u64; 2]) -> Option<u32> {
    let address = engine::entity_from_script_handle(car);
    if !engine::plausible(address) || unsafe { engine::entity_type(address) } != 2 {
        return None;
    }
    let id = unsafe { engine::entity_id(address) };
    if id & 0x003E0000 != 0x00040000 {
        return None;
    }
    Some(id)
}

pub struct Vehicle {
    address: usize,
    component: usize,
    record: usize,
    id: u32,
}

pub fn service_zone(g: &Game) -> Option<Area> {
    let pos = g.player().ok()?.entity().position().ok()?;
    if !pos.x.is_finite() || !pos.y.is_finite() || !pos.z.is_finite() {
        return None;
    }
    Some(
        if tag_rule::near_euroform(crate::policy::TEMPESTA, pos.x, pos.y, pos.z) {
            Area::Euroform
        } else if tag_rule::near_shop(pos.x, pos.y, pos.z) {
            Area::Pay
        } else {
            Area::Road
        },
    )
}

unsafe fn get(rva: usize, id: u32) -> usize {
    // SAFETY: private callers use only verified ECS getters (u32 -> pointer).
    let call: unsafe extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(hooks::game_base() + rva) };
    unsafe { call(id) }
}

// All optional metadata reads use VIper's read guard. Only the returned
// value escapes, never a borrow into engine-managed memory.
pub(crate) fn read<const N: usize>(address: usize) -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    // SAFETY: this stack buffer is disjoint from the live game object and
    // the read occurs in the script lock or the stock material collector.
    unsafe { viper::__private::rt::sys::try_read_bytes(address, &mut bytes) }.then_some(bytes)
}
pub(crate) fn word(address: usize) -> Option<u32> {
    read(address).map(u32::from_le_bytes)
}
pub(crate) fn pointer(address: usize) -> Option<usize> {
    read(address).map(usize::from_le_bytes)
}

/// The HUD may ask for the model before our first driver poll. The caller
/// has already read the stock Tempesta label from the handle. Confirm the
/// Valiant by its fitted standout part, without invoking any script command.
pub(crate) fn valiant_at_entry(car: [u64; 2]) -> bool {
    let base = hooks::game_base();
    if base == 0 || hooks::game_size() != 0x0B06D000 || !signatures(base, CODE) {
        return false;
    }
    let address = engine::entity_from_script_handle(car);
    // SAFETY: this runs inside the stock script handler, after its validated
    // vehicle lookup. The live entity is consumed synchronously, never held.
    if !engine::plausible(address) || unsafe { engine::entity_type(address) } != 2 {
        return false;
    }
    let id = unsafe { engine::entity_id(address) };
    if id & 0x003E0000 != 0x00040000 {
        return false;
    }
    let component = unsafe { get(APPEARANCE, id) };
    if !engine::plausible(component) || pointer(component + 8).map(|p| p & !15) != Some(address) {
        return false;
    }
    let (Some(count @ 1..=512), Some(entries)) =
        (word(component + 0x304), pointer(component + 0x308))
    else {
        return false;
    };
    engine::plausible(entries)
        && (0..count as usize).any(|i| {
            pointer(entries + 8 * i)
                .filter(|&ptr| engine::plausible(ptr))
                .and_then(|ptr| word(ptr + 0x20))
                == Some(crate::policy::VALIANT_PART)
        })
}

impl Vehicle {
    /// # Safety
    /// Call only after supported(), in the script lock for a live driver.
    /// Drop the result before leaving the lock.
    pub unsafe fn resolve(g: &Game, owned: Owned) -> Option<Self> {
        let handle = ScriptHandle(owned.car);
        let car = g.vehicle_from_handle(handle)?;
        if car.model().ok()?.hash() != crate::policy::TEMPESTA
            || car.driver().ok()??.entity().handle().ok()?
                != g.player().ok()?.entity().handle().ok()?
            || !names::same_serial(g, owned)
            || !names::confirmed(g, owned)
        {
            return None;
        }
        let address = engine::entity_from_script_handle(owned.car);
        if !engine::plausible(address) || unsafe { engine::entity_type(address) } != 2 {
            return None;
        }
        let id = unsafe { engine::entity_id(address) };
        if id & 0x003E0000 != 0x00040000 {
            return None;
        }
        let component = unsafe { get(APPEARANCE, id) };
        let record = unsafe { get(VEHICLE_RECORD, id) };
        if !engine::plausible(component)
            || !engine::plausible(record)
            || pointer(component + 8)? & !15 != address
        {
            return None;
        }
        Some(Self {
            address,
            component,
            record,
            id,
        })
    }

    pub fn entity_id(&self) -> u32 {
        self.id
    }

    // At most once after activating a verified car with a complete tint.
    // Do not queue work if the engine already has a rebuild pending.
    pub fn request_materials(&self, car: [u64; 2]) {
        let base = hooks::game_base();
        if !self.still_live(car)
            || self.kit() != tag_rule::CIVILIAN
            || !signatures(base, MATERIAL_CODE)
            || !read::<1>(self.component + 0x4e9).is_some_and(|b| b[0] & 0x62 == 0)
        {
            return;
        }
        // SAFETY: the stock request takes the live vehicle in RCX. It obtains
        // the appearance component again and calls its normal notification.
        let request: unsafe extern "C" fn(usize) =
            unsafe { core::mem::transmute(base + REQUEST_MATERIALS) };
        unsafe { request(self.address) };
        viper::log!("PoliceRegistration: glass requested initial material update");
    }

    pub fn kit(&self) -> u32 {
        // Stock GET_VEHICLE_MOD_KIT_HASH reads this field. Zero never
        // qualifies as either of the two allowed kits.
        word(self.component + 0x2E0).unwrap_or_default()
    }

    pub fn presets(&self) -> Option<[u32; 2]> {
        // The active preset and GET_PREDEFINED_VEHICLE_HASH(h, true)
        // belong to different components. Neither may change.
        Some([word(self.component + 0x2E4)?, word(self.record + 0x140)?])
    }

    pub fn law_bits(&self) -> Option<u8> {
        // The IS_VEHICLE_STOLEN handler uses this same component and byte.
        let ptr = unsafe { get(LAW, self.id) };
        if !engine::plausible(ptr) {
            return None;
        }
        Some(read::<1>(ptr + 0xE0)?[0])
    }

    pub fn parts(&self) -> Option<Vec<u32>> {
        // The current-item-in-slot implementation (01244DC0) scans these
        // definitions in order. Include all of them, even ones that cannot
        // be bought or that the SDK would omit from its usable item list.
        let count = word(self.component + 0x304)? as usize;
        let entries = pointer(self.component + 0x308)?;
        if !(1..=512).contains(&count) || !engine::plausible(entries) {
            return None;
        }
        let mut ids = Vec::with_capacity(count);
        for i in 0..count {
            let item = pointer(entries + 8 * i)?;
            if !engine::plausible(item) {
                return None;
            }
            ids.push(word(item + 0x20)?);
        }
        Some(ids)
    }

    pub fn still_live(&self, car: [u64; 2]) -> bool {
        engine::entity_from_script_handle(car) == self.address
            && unsafe { engine::entity_id(self.address) == self.id }
            && unsafe { get(APPEARANCE, self.id) } == self.component
            && pointer(self.component + 8).is_some_and(|p| p & !15 == self.address)
            && unsafe { get(VEHICLE_RECORD, self.id) } == self.record
    }

    // The stock add path tests the pending-add list at +288. Its counterpart
    // queues removals at +290. Both use a u32 count at +0c. Don't switch
    // specs or refill any slot while the current equipment is being assembled.
    pub fn settled(&self) -> bool {
        [0x288, 0x290].into_iter().all(|off| {
            pointer(self.component + off).is_some_and(|ptr| {
                ptr == 0 || (engine::plausible(ptr) && word(ptr + 0xc) == Some(0))
            })
        })
    }

    fn item_slot(g: &Game, part: u32) -> Option<u32> {
        if g.command_handler(ITEM_SLOT) != Some(hooks::game_base() + 0x04A86C40) {
            return None;
        }
        let mut args = Args::new();
        args.u32(part);
        // SAFETY: GET_VEHICLE_MOD_ITEM_SLOT(item) -> slot.
        let key = unsafe { g.call_by_hash(ITEM_SLOT, &args, 1) }?.u32();
        (!matches!(key, 0 | u32::MAX)).then_some(key)
    }

    // Only the exact part in an eligible slot that is still empty on this
    // car. Use the normal fit command, never replay a vehicle preset.
    pub fn refill(&self, g: &Game, h: ScriptHandle, slot: u32, part: u32) -> bool {
        let base = hooks::game_base();
        if part == 0
            || !(crate::valiant_rule::KEEP_SLOTS.contains(&slot)
                || wheels::SLOTS.contains(&slot)
                || wheels::SURFACES.contains(&slot))
            || g.command_handler(ADD_ITEM) != Some(base + 0x04A7E390)
            || !signatures(base, FIT_CODE)
            || !self.still_live(h.0)
            || self.kit() != tag_rule::CIVILIAN
            || Self::item_slot(g, part) != Some(slot)
            || crate::item(g, h, slot).ok() != Some(0)
        {
            return false;
        }
        if part == wheels::FULL_COLOUR
            && (slot != wheels::LAYOUT
                || crate::item(g, h, wheels::EXTRA_SURFACE).ok() != Some(0)
                || wheels::SURFACES
                    .into_iter()
                    .zip(wheels::COLOURED)
                    .any(|(slot, id)| {
                        Self::item_slot(g, id) != Some(slot)
                            || crate::item(g, h, slot).ok() != Some(0)
                    }))
        {
            return false;
        }
        let mut args = Args::new();
        args.handle(h).u32(part);
        // SAFETY: (vehicle, part hash) -> void. Use the verified handler.
        // On this SDK revision the helper called "add" maps to the removal
        // hash BAF45734DD937C4E. It must not be used for recovery.
        unsafe { g.call_by_hash(ADD_ITEM, &args, 0) }.is_some()
    }

    // Read the same slot-specific catalog as the stock garage. Do this
    // only once per drive or kit change. Never queue a trial part.
    pub fn catalog(&self, g: &Game) {
        let base = hooks::game_base();
        if self.kit() != tag_rule::CIVILIAN
            || g.command_handler(ITEM_SLOT) != Some(base + 0x04A86C40)
            || !signatures(base, CATALOG_CODE)
        {
            viper::log!("PoliceRegistration: catalog readback unavailable on this build");
            return;
        }
        let read_slot = |slot: u32| -> Option<Vec<u32>> {
            let mut list = GameList::default();
            // SAFETY: stock slot enumerator, verified above, (ecs, slot,
            // output list). Its buffer must be released by the game. Results
            // are read in this call only and never handed to Rust's allocator.
            let enumerate: unsafe extern "C" fn(u32, u32, *mut GameList) =
                unsafe { core::mem::transmute(base + ITEMS_FOR_SLOT) };
            let release: unsafe extern "C" fn(usize) =
                unsafe { core::mem::transmute(base + FREE_LIST) };
            unsafe { enumerate(self.id, slot, &mut list) };
            if list.data == 0 {
                return (list.count == 0).then(Vec::new);
            }
            if !engine::plausible(list.data) {
                return None;
            }
            let result = if list.count <= list.capacity && list.count <= 4096 {
                // Copy through the read guard before freeing the game's
                // buffer. All bit patterns are valid in this u32 array.
                let mut keys = vec![0u32; list.count as usize];
                let bytes = unsafe {
                    core::slice::from_raw_parts_mut(keys.as_mut_ptr().cast::<u8>(), keys.len() * 4)
                };
                (bytes.is_empty()
                    || unsafe { viper::__private::rt::sys::try_read_bytes(list.data, bytes) })
                .then_some(keys)
            } else {
                None
            };
            unsafe { release(list.data) };
            result
        };
        let result = compare_catalog(|id| Self::item_slot(g, id), read_slot);
        viper::log!(
            "PoliceRegistration: base catalog body={}/{} front tint={}/{} absent={:08X?} unresolved={:08X?} shared equipment slots (item IDs)={:08X?}",
            result.body, TEMPESTA_OPTIONS.len(), result.tints, FRONT_TINTS.len(),
            result.absent, result.unresolved, result.shared
        );
    }

    /// # Safety
    /// The caller must validate identity, kit, catalog and protected parts
    /// under the same lock. Only the two native Tempesta specs are permitted.
    pub unsafe fn switch(&self, from: u32, to: u32) -> bool {
        if self.kit() != from
            || !matches!(
                (from, to),
                (tag_rule::POLICE, tag_rule::CIVILIAN) | (tag_rule::CIVILIAN, tag_rule::POLICE)
            )
        {
            return false;
        }
        let set: unsafe extern "C" fn(usize, u32) =
            unsafe { core::mem::transmute(hooks::game_base() + SET_SPEC) };
        unsafe { set(self.component, to) };
        true
    }
}
