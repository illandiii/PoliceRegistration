//! Traffic service for the stock siren. A script-locked query and the
//! game's own deferred add/remove requests. No writes to the list or kit.
//!
//! Drivers read their exclusions from the vehicle AI component (04E24670),
//! flag 67 of that component included. GET/SET_TRANSPORT_CONFIG_FLAG use
//! another component (04EB3780, doors and access) with its own flag 67, so
//! up to 0.17 the plugin cleared a flag the traffic never looks at.
use crate::{vehicle_api, SIREN};
use viper::{__private::rt::engine, hooks, Game};

const COMMANDS: &[(u64, usize)] = &[(SIREN, 0x04A8A7E0)];
// 1.0.2.1: list lookup, both event builders, their bounded callbacks,
// the traffic filter, the source's road link and the siren query.
const CODE: &[(usize,&[u8])] = &[
    (0x04EB35F0, b"\x8b\x15\x0e\x4d\x33\x05\x48\x8d\x05\x03\x4d\x33\x05\x48\x8d\x44\x90\x08"),
    (0x04EB3612, b"\x41\x39\x08\x74\x0d\x49\x83\xc0\x04\x48\x83\xc2\xfc\x75\xf1\x49\x89\xc0\x49\x39\xc0\x0f\x95\xc0\xc3"),
    (0x019B8420, b"\x48\x83\xec\x58\x48\x8d\x05\xd5\xfe\x82\x08\x4c\x8d\x44\x24\x28\x48\x8d\x54\x24\x38\x4c\x8d\x0d\x84\x80"),
    (0x019B843C, b"\x49\x89\x00\x41\x89\x48\x08\x4c\x89\x02\x4c\x8d\x05\xe3\x9c\x49\x01\xb9\x04\x00\x00\x00"),
    (0x019B8465, b"\xe8\x16\xd7\x92\xfe\x90\x48\x83\xc4\x58\xc3"),
    (0x019B8F10, b"\x48\x83\xec\x58\x48\x8d\x05\xe5\xf3\x82\x08\x4c\x8d\x44\x24\x28\x48\x8d\x54\x24\x38\x4c\x8d\x0d\x94\x75"),
    (0x019B8F2C, b"\x49\x89\x00\x41\x89\x48\x08\x4c\x89\x02\x4c\x8d\x05\xa3\x91\x49\x01\xb9\x04\x00\x00\x00"),
    (0x019B8F55, b"\xe8\x26\xcc\x92\xfe\x90\x48\x83\xc4\x58\xc3"),
    (0x02E5214B, b"\x46\x39\x4c\x10\x08\x74\x1c\x49\x83\xc2\x04\x4c\x39\xd2\x75\xf0\x44\x3b\x00\x74\x0e"),
    (0x02E520E0, b"\x48\x8b\x01\x8b\x50\x04\x48\x85\xd2\x74\x21\x44\x8b\x51\x08\x49"),
    (0x0513B820, b"\x56\x48\x83\xec\x20\x89\xce\xe8\x24\x00\x00\x00\x84\xc0\x75\x11"),
    (0x0513B850, b"\x48\x83\xec\x28\xe8\x57\x7c\xd8\xff\x48\x85\xc0\x74\x1f\x8b\x48\x1c\xf6\xc1\x08\x75\x13"),
    (0x04E24610, b"\x56\x48\x83\xec\x20\x89\xd6\xe8\x24\x00\x00\x00\x48\x85\xc0\x74\x18\x89\xf1\xc1\xe9\x05\x8b"),
    (0x04E24640, b"\x48\x83\xec\x28\xe8\x27\x00\x00\x00\x48\x85\xc0\x74\x12\x48\x83\x78\x08\x10\x72\x0b\x48\x05\xd0\x27\x00\x00"),
    (0x0513B393, b"\xe8\x88\x04\x00\x00\x84\xc0\x0f\x85\xce\x03\x00\x00"),
    (0x0513B830, b"\x89\xf1\xba\x43\x00\x00\x00\x48\x83\xc4\x20\x5e\xe9\xcf\x8d\xce\xff"),
    (0x04F57CAB, b"\x8b\x42\x18\x89\x81\x94\x07\x00\x00\x48\x8b\x42\x10\x48\x89\x81\x8c\x07\x00\x00"),
    (0x04F85630, b"\x48\x83\xec\x28\xe8\x07\xf0\xe9\xff\x48\x8d\x88\x50\x06\x00\x00\x48\x85\xc0\x48\x0f\x45\xc1\x48\x83\xc4\x28\xc3"),
    (0x04EB5740, b"\x66\x83\xf9\xff\x0f\x95\xc1\x66\x83\xfa\xff\x0f\x95\xc0\x20\xc8\xc3"),
    (0x04A8A80E, b"\xe8\x5d\xc6\x01\x00"),
    (0x051BA590, b"\xf6\xc1\x38\x0f\x95\xc0\xc3"),
    (0x03E95DE0, b"\x38\x0d\x52\xb0\xfa\x05\x74\x06\x88\x0d\x4a\xb0\xfa\x05\xc3"),
];

pub fn supported(g: &Game) -> bool {
    let base = hooks::game_base();
    vehicle_api::supported(g)
        && COMMANDS
            .iter()
            .all(|&(key, rva)| g.command_handler(key) == Some(base + rva))
        && vehicle_api::signatures(base, CODE)
}

/// Query the actual traffic-side exclusion. Read only, never lifted here.
/// Call only after supported(), in the script lock for a live vehicle ID.
pub unsafe fn filtered(id: u32) -> bool {
    let check: unsafe extern "C" fn(u32) -> u8 =
        unsafe { core::mem::transmute(hooks::game_base() + 0x0513B820) };
    unsafe { check(id) != 0 }
}

/// Call only after supported(), in the script lock for a live vehicle ID.
pub unsafe fn listed(id: u32) -> bool {
    // The engine returns the boolean in AL. The other bytes are unspecified.
    let contains: unsafe extern "C" fn(u32) -> u8 =
        unsafe { core::mem::transmute(hooks::game_base() + 0x04EB35F0) };
    unsafe { contains(id) != 0 }
}

/// Whether the car currently has a road link. Drivers match lanes with it,
/// so off the road network nobody yields, exactly as with a stock patrol
/// car. Same call rules as listed().
pub unsafe fn on_road(id: u32) -> bool {
    let link: unsafe extern "C" fn(u32) -> usize =
        unsafe { core::mem::transmute(hooks::game_base() + 0x04F85630) };
    let link = unsafe { link(id) };
    // The test of 04EB5740: first and last node index both set.
    engine::plausible(link)
        && [0, 8].into_iter().all(|at| {
            vehicle_api::read::<2>(link + at).is_some_and(|v| u16::from_le_bytes(v) != u16::MAX)
        })
}

/// Call only after supported(), in the script lock for a live vehicle ID.
pub unsafe fn queue(id: u32, active: bool) {
    // Same paths as the normal siren transition at 019B80D7 / 019B80E8.
    // Using just the events also leaves the vehicle AI's own bit 0 alone.
    let rva = if active { 0x019B8420 } else { 0x019B8F10 };
    let submit: unsafe extern "C" fn(u32) =
        unsafe { core::mem::transmute(hooks::game_base() + rva) };
    unsafe { submit(id) }
}
