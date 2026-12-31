//! Eligibility and change detection for registered cars. No game calls here.
use crate::{policy, tag_rule};
use alloc::vec::Vec;

/// Only remember serials in this game session. This lets the inventory callback
/// match cars seen before the phone opens, or vice versa, without retaining a
/// pointer to a vehicle, script object or save.
pub struct Serials<const N: usize> {
    entries: [u32; N],
    next: usize,
}

impl<const N: usize> Serials<N> {
    pub const fn new() -> Self {
        Self {
            entries: [0; N],
            next: 0,
        }
    }
    pub fn contains(&self, id: u32) -> bool {
        policy::valid_serial(id) && self.entries.contains(&id)
    }
    pub fn remember(&mut self, id: u32) {
        if policy::valid_serial(id) && !self.contains(id) {
            self.entries[self.next] = id;
            self.next = (self.next + 1) % N;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    pub car: [u64; 2],
    pub serial: u32,
}

impl Owned {
    // Requires an already identified Valiant in the player's driver seat.
    // Parked story cars carry a serial too, and the stolen flag is still
    // clear for a moment after taking one. Only a matching record in the
    // player's inventory proves a registration.
    pub fn confirmed(self, inventory: bool) -> bool {
        self.car[0] != 0 && policy::valid_serial(self.serial) && inventory
    }
}

// These are the two vehicle-specific bits set by the stock commands when
// given false. They are read back, never written directly.
pub const EXEMPT_FROM_SIGHTING: u8 = 0x40;
pub const NOT_WANTED: u8 = 0x04;

// Runtime part names use the unprefixed asset hashes. The VEHICLEMOD_*
// catalog item IDs are a different set and cannot be fitted in these slots.
pub const FRONT_CANARDS: [u32; 3] = [0x0CBFF54B, 0x77524E5A, 0xBB82D9DA];
pub const FRONT_SPLITTERS: [u32; 3] = [0xB30411A3, 0xABA2F331, 0x815CAD49];
pub const FRONT_TINTS: [u32; 3] = [0x2B1C3691, 0x3D6B5B2B, 0x2FA4BF9E];

// Named Tempesta upgrades in the item catalog, excluding livery layers.
// Several have separate subslots (canards, skirts, splitters, roof bars).
// Use the fitted definitions so these still count when the parent bumper
// or roof slot is unchanged. The stock kit alone defines what can be bought.
pub const TEMPESTA_OPTIONS: [u32; 36] = [
    0x93FAF852, // tempesta_bonnet_01
    0xCC55E90B, // tempesta_bonnet_02
    0x0CBFF54B, // tempesta_bumf_canards_histr_01
    0x77524E5A, // tempesta_bumf_canards_histr_11
    0xBB82D9DA, // tempesta_bumf_canards_histr_24
    0x0CE482A4, // tempesta_diffuser_01
    0x1C362147, // tempesta_diffuser_02
    0x02B4739E, // tempesta_exhaust_histr_19
    0x064D0FA3, // tempesta_exhaust_histr_22
    0x148AAC1E, // tempesta_exhaust_histr_23
    0x9B865B6F, // tempesta_int_cage_histr_03
    0x55A654B0, // tempesta_lights_bon_offr_01
    0xB95297DD, // tempesta_lights_roof_offr_03
    0xBF65AFA1, // tempesta_roof_att_histr_mnt_01
    0x03DC3889, // tempesta_roof_att_histr_mnt_07
    0x18ADBB88, // tempesta_roof_att_histr_sml_13
    0x56D26E0F, // tempesta_roof_att_offr_mnt_02
    0xC9977148, // tempesta_roof_att_retro_sml_mnt_01
    0x4BC9F5B3, // tempesta_roof_att_retro_sml_mnt_02
    0x29EBC0BF, // tempesta_roof_scoop_histr_04
    0x0128EF36, // tempesta_roof_scoop_histr_08
    0x3200D1F9, // tempesta_roof_scoop_histr_13
    0xA0F54FA8, // tempesta_skirt_split_histr_01
    0xAB236404, // tempesta_skirt_split_histr_02
    0xD039B0FC, // tempesta_skirt_split_histr_14
    0xFFA68FD9, // tempesta_skirt_split_histr_16
    0xE186D29A, // tempesta_skirt_split_histr_21
    0xB30411A3, // tempesta_splitter_histr_04
    0xABA2F331, // tempesta_splitter_histr_28
    0x815CAD49, // tempesta_splitter_histr_32
    0xF76E9F00, // tempesta_spoiler_histr_12
    0x08704103, // tempesta_spoiler_histr_13
    0x61D173C8, // tempesta_spoiler_histr_18
    0x5362D6E7, // tempesta_spoiler_histr_19
    0x4EB44B4E, // tempesta_spoiler_histr_30
    0x1F9BF139, // tempesta_towing_histr_03
];

pub fn fitted_options(parts: &[u32]) -> u64 {
    let mut mask = 0u64;
    for (i, part) in TEMPESTA_OPTIONS.iter().enumerate() {
        if parts.contains(part) {
            mask |= 1 << i;
        }
    }
    mask
}

#[derive(Default)]
pub struct Catalog {
    pub body: usize,
    pub tints: usize,
    pub absent: Vec<u32>,
    pub unresolved: Vec<u32>,
    pub shared: Vec<u32>,
}

// Resolve each reference part to its own game slot. Check each distinct
// slot once, including subslots. This is diagnostic only. An absent item
// never causes a purchase, replacement, or a retry of the kit change.
pub fn compare_catalog(
    mut slot_of: impl FnMut(u32) -> Option<u32>,
    mut offers: impl FnMut(u32) -> Option<Vec<u32>>,
) -> Catalog {
    let mut result = Catalog::default();
    let mut slots: Vec<(u32, Option<Vec<u32>>)> = Vec::new();
    for id in TEMPESTA_OPTIONS.into_iter().chain(FRONT_TINTS) {
        let Some(slot) = slot_of(id) else {
            result.unresolved.push(id);
            continue;
        };
        let idx = slots
            .iter()
            .position(|(key, _)| *key == slot)
            .unwrap_or_else(|| {
                slots.push((slot, offers(slot)));
                slots.len() - 1
            });
        match &slots[idx].1 {
            None => result.unresolved.push(id),
            Some(ids) if !ids.contains(&id) => result.absent.push(id),
            Some(_) => {
                if FRONT_TINTS.contains(&id) {
                    result.tints += 1;
                } else {
                    result.body += 1;
                }
                if KEEP_SLOTS.contains(&slot) {
                    result.shared.push(id);
                }
            }
        }
    }
    result
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LawChanges {
    pub influence: bool,
    pub wanted: bool,
    pub stolen: bool,
}

impl LawChanges {
    pub fn needed(bits: u8, stolen: bool) -> Self {
        Self {
            influence: bits & EXEMPT_FROM_SIGHTING == 0,
            wanted: bits & NOT_WANTED == 0,
            stolen,
        }
    }
    pub fn any(self) -> bool {
        self.influence || self.wanted || self.stolen
    }
}

// Positions in this snapshot correspond to the same part slots on both kits.
// All nonempty part definitions are compared separately, including the body.
pub const KEEP_SLOTS: [u32; 11] = [
    0x805D8F10,
    0x46268FEE, // livery, second layer
    crate::wheels::RIMS,
    crate::wheels::LAYOUT,
    crate::wheels::TYRES, // style, factory layout, tyre
    0x290F4879,
    0x89FF4ACF,
    0x3DF45510,
    0x6BB95519, // lamps and sound
    0x2964C66A,
    crate::wheels::ROOFBAR, // light pattern and Valiant siren bar
];
pub const MOD_SLOTS: [u32; 17] = [
    0xE7A4B1F5, 0x8D48FD33, // bumpers
    0x75139CD6, 0x1466F110, 0x312AAB15, 0x40C38113, 0x8148C386, 0xA008B82C, 0x8ECA95B0, 0xA6C3459D,
    0x8FA5BFC6, // tint
    0x1324C9DA, 0x3A25339A, 0x03BC4FB4, 0xE6DE018F, 0xCF237743, 0xFB1F80FF, // performance
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub keep: [u32; KEEP_SLOTS.len()],
    pub mods: [u32; MOD_SLOTS.len()],
    pub options: u64,
}

impl Appearance {
    pub fn signature(&self) -> bool {
        self.keep[8] == policy::POLICE_SOUND && [self.keep[9], self.keep[0]] == policy::VALIANT_TRIM
    }

    pub fn can_switch(&self, kit: u32, item: Option<u32>, parts: &[u32]) -> bool {
        kit == tag_rule::POLICE
            && item == Some(tag_rule::TEMPESTA_ITEM)
            && self.signature()
            && !parts.is_empty()
            && self.keep.iter().all(|&id| id == 0 || parts.contains(&id))
    }
}

/// A workshop visit never stores a pointer. Its owner is part of the driver
/// state and any car/serial change discards the whole visit.
#[derive(Clone, Copy)]
pub struct Visit {
    before: Appearance,
    outside: Option<Appearance>,
}

impl Visit {
    // Restore only a previously fitted item in a now-empty slot. A live
    // replacement always wins, including a change between rim/livery slots.
    // Wait for two matching, settled observations outside the workshop.
    pub fn sample(
        visit: &mut Option<Self>,
        near: Option<bool>,
        settled: bool,
        look: Appearance,
    ) -> [u32; KEEP_SLOTS.len()] {
        let mut missing = [0; KEEP_SLOTS.len()];
        if near == Some(true) && visit.is_none() && settled && look.signature() {
            *visit = Some(Self {
                before: look,
                outside: None,
            });
        }
        let Some(active) = visit.as_mut() else {
            return missing;
        };
        if !settled || near != Some(false) {
            active.outside = None;
            return missing;
        }
        if active.outside.replace(look) != Some(look) {
            return missing;
        }
        let old = active.before;
        *visit = None;
        // A sale must leave a new, unrelated part. Removals, a new wrap
        // alone, preview changes and reordering are insufficient evidence.
        if (look.options & !old.options) == 0
            && !look
                .mods
                .iter()
                .zip(old.mods)
                .any(|(&now, before)| now != 0 && now != before)
        {
            return missing;
        }
        let changed = |i: usize| look.keep[i] != 0 && look.keep[i] != old.keep[i];
        let livery_changed = (0..2).any(changed);
        let rims_changed = (2..4).any(changed);
        for (i, dst) in missing.iter_mut().enumerate() {
            if look.keep[i] != 0 {
                continue;
            }
            if i < 2 && livery_changed {
                continue;
            }
            if (2..=4).contains(&i) && rims_changed {
                continue;
            }
            *dst = old.keep[i];
        }
        missing
    }
}
