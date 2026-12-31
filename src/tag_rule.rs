pub const KEY: u32 = 0xD21F1E31;
pub static PROBE: [u64; 6] = [0, 1, 4, 0, 0, KEY as u64];

#[derive(Clone, Copy)]
pub struct Window {
    pub car: [u64; 2],
    pub driver: [u64; 2],
    pub until: u64,
}

impl Window {
    /// # Safety
    /// Non-null pointers must reference a live vehicle handle and a 1.0.2.1
    /// script array with its count at +8 and, when nonempty, first key at +40.
    pub unsafe fn answer(&self, found: u8, car: *const [u64; 2], query: *const u8, now: u64) -> u8 {
        if found == 0
            || now >= self.until
            || car.is_null()
            || query.is_null()
            || unsafe { car.read_unaligned() } != self.car
            || unsafe { query.add(8).cast::<u32>().read_unaligned() } != 1
            || unsafe { query.add(40).cast::<u32>().read_unaligned() } != KEY
        {
            return found;
        }
        0
    }
}

pub const POLICE: u32 = 0xBADBDC96;
pub const CIVILIAN: u32 = 0xC26DB349;
// Registration uses the base-model shop entry. The catalog buy_price is
// a separate field and must never be treated as a registration quote.
pub const TEMPESTA_ITEM: u32 = 0x30261540;
pub const TEMPESTA_REGISTRATION: u32 = 38_750;

// Model, police kit (0 for a shared kit), ordinary kit. Cross-checked
// with Kerosene vehicle_parts.txt and Save Garage's police specs.
pub const FLEET: &[(u64, u32, u32)] = &[
    (crate::policy::TEMPESTA, POLICE, CIVILIAN),  // tempesta
    (0x96F79E5E3405B7E9, 0x40AAA8F5, 0xC5D61E8B), // coquette4
    (0xE72C86983FEF4C16, 0x5542604E, 0xA547B790), // lowline
    (0xBF0A70C52349C98F, 0xE94C8542, 0x4F76927A), // stanierg2
    (0x090032E09079F6FE, 0x70612BE3, 0xB15D46FF), // bison1800
    (0xFDA9BEA1D416F987, 0x4990D39E, 0x49A3D05B), // blast
    (0x813B4B530E463889, 0x00000000, 0x96948428), // brigade
    (0x006FB8715D528CAE, 0xD5B0C1FB, 0xE61A7EEB), // buffalo6
    (0x4A107770FE63D53A, 0xF2ECAA9D, 0x8FC5D841), // buffalo
    (0x1E4C5B339626C217, 0x672D55BC, 0x90680C90), // gauntlet4
    (0x1226EFAFEE3CCE80, 0xEFA1BC7E, 0x1456E9C9), // granger
    (0x0969E976D376E60B, 0xFA0FA8ED, 0x31976EFF), // landstalker2
    (0xAB8A9425D879B1C4, 0x3EB95635, 0x9B6022CF), // montagne
    (0x0BB9FDEFC4BDE3DB, 0x9A153EB0, 0xDF4CD0F8), // riot
    (0x96CED66C211414ED, 0x186742C0, 0xDA5C6966), // aleutian
    (0x9F29DF31FB88898F, 0xD64503B7, 0x55A7A961), // bison900
    (0x6D2E53BDC0867BE1, 0x07EF3140, 0xB662C1F3), // burrito
    (0xBD6121AD56729DC4, 0x9E5792E8, 0xDE7B4163), // stockade
    (0x4F973E5E23201EB3, 0x4AA3E1C7, 0xD62C3613), // patriot3
    (0xEAA63C6E490A96D5, 0x00000000, 0xA0EE47F3), // granger3600lx
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Profile {
    pub model: u64,
    pub fitted: u32,
    pub civilian: u32,
}

impl Profile {
    pub fn registration_matches(self, item: Option<u32>) -> bool {
        self.model != crate::policy::TEMPESTA
            || (self.civilian == CIVILIAN && item == Some(TEMPESTA_ITEM))
    }
}

pub fn identify(model: u64, fitted: u32, sound: u32, lights: u32, livery: u32) -> Option<Profile> {
    let &(_, police, civilian) = FLEET.iter().find(|row| row.0 == model)?;
    if fitted == 0 || (fitted != police && fitted != civilian) {
        return None;
    }
    // A standard kit alone never identifies a police vehicle. Stockade and
    // Patriot also have security and military configurations on the second kit.
    let shared = fitted == civilian || matches!(model, 0xBD6121AD56729DC4 | 0x4F973E5E23201EB3);
    if shared {
        let emergency_lights = matches!(
            lights,
            0xECEABCD5
                | 0x17D1D9DD
                | 0x5603AC09
                | 0x62B94DC3
                | 0x7E6C0562
                | 0x82972784
                | 0x870403EA
        );
        let siren = matches!(sound, 0xE98F6CA0 | 0x0E9C0DE4);
        let blast = model == 0xFDA9BEA1D416F987
            && matches!(
                livery,
                0x1748E4B5 | 0x414D456D | 0x87D11B54 | 0xA2270D87 | 0xD22E120B
            );
        let valiant = model == crate::policy::TEMPESTA && livery == 0x37691CAD && siren;
        if !(valiant || (emergency_lights && (siren || blast))) {
            return None;
        }
    }
    Some(Profile {
        model,
        fitted,
        civilian,
    })
}

// The E47A9882 module is imported by the running 9866AF61 program.
// The free-roam script does additional kit reads for this vehicle.
pub const SHOP_PROGRAM: u32 = 0x9866AF61;
pub const FREE_ROAM: u32 = 0x5B5EEFFE;

// GTAVIMap via Save Garage's places.json, pay-n-spray. Allow an approach
// beyond the shutter so eligibility can be decided while driving up.
const SHOPS: &[(i16, i16, i16)] = &[
    (-638, -253, 6),
    (-5745, 6643, 14),
    (-1834, 357, 3),
    (-2494, -6037, 7),
    (-4202, -258, 11),
    (-6307, -669, 7),
    (1480, 2145, 7),
    (317, 3758, 3),
    (-1083, 6519, 28),
    (-441, 1750, 2),
    (1832, 916, 4),
    (-1129, 1209, 4),
    (-1572, -1625, 4),
    (-6432, -6283, 2),
    (-6578, 3906, 7),
    (-2957, -3443, 10),
    (-2700, 4015, 25),
    (-4984, -3438, 4),
    (125, 289, 2),
];

pub fn near_shop(x: f32, y: f32, z: f32) -> bool {
    SHOPS.iter().any(|&location| nearby(x, y, z, location))
}

// GTAVIMap via Save Garage, mod-shops / Euroform Automotive.
pub fn near_euroform(model: u64, x: f32, y: f32, z: f32) -> bool {
    model == crate::policy::TEMPESTA && nearby(x, y, z, (-1155, -127, 1))
}

fn nearby(x: f32, y: f32, z: f32, (sx, sy, sz): (i16, i16, i16)) -> bool {
    let dx = x - f32::from(sx);
    let dy = y - f32::from(sy);
    dx * dx + dy * dy <= 160. * 160. && (z - f32::from(sz)).abs() <= 35.
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub near: bool,
    pub euroform: bool,
    pub scripts: [u32; 8],
    pub checked: u64,
    pub free_roam: u32,
    pub seen: [u32; 16],
}

impl Scope {
    pub fn record(&mut self, id: u32, program: u32) {
        if id == 0 {
            return;
        }
        if program == SHOP_PROGRAM {
            if !self.scripts.contains(&id) {
                if let Some(slot) = self.scripts.iter_mut().find(|slot| **slot == 0) {
                    *slot = id;
                }
            }
        } else if program == FREE_ROAM {
            self.free_roam = id;
        } else {
            self.seen[id as usize % 16] = id;
        }
    }
    pub fn needs_lookup(&self, id: u32) -> bool {
        id != 0
            && self.near
            && id != self.free_roam
            && !self.scripts.contains(&id)
            && self.seen[id as usize % 16] != id
    }

    pub fn allows(&self, script: u32, now: u64) -> bool {
        self.near
            && script != 0
            && self.scripts.contains(&script)
            && now.saturating_sub(self.checked) < 1000
    }
}

#[derive(Clone, Copy)]
pub struct Access {
    pub window: Window,
    pub profile: Profile,
    pub scope: Scope,
    pub ped: usize,
    // Counts exclude the mod's own checks. Preserve the last unrecognized
    // caller per query to diagnose program differences across game builds.
    pub counts: [u32; 4],
    pub other: [u32; 4],
    pub shop_seen: u32,
    pub catalog: Catalog,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Catalog {
    pub free_roam_kit_reads: u32,
    pub shop_item: Option<u32>,
    pub free_roam_item: Option<u32>,
}

impl Access {
    pub fn allows(&mut self, slot: usize, script: u32, probe: bool, now: u64) -> bool {
        if now >= self.window.until {
            return false;
        }
        if probe {
            return true;
        }
        if !self.scope.allows(script, now) {
            if self.scope.near {
                self.other[slot] = script;
            }
            return false;
        }
        // Only a tag or kit read on the exact car establishes a shop session.
        if slot <= 1 {
            self.shop_seen = script;
        }
        self.counts[slot] = self.counts[slot].saturating_add(1);
        true
    }
    fn catalog_caller(&self, script: u32, now: u64) -> bool {
        script != 0
            && script == self.scope.free_roam
            && self.scope.allows(self.shop_seen, now)
            && now < self.window.until
    }
    pub fn kit(&mut self, found: u32, car: [u64; 2], script: u32, probe: bool, now: u64) -> u32 {
        if found != self.profile.fitted || car != self.window.car {
            return found;
        }
        if !probe && self.catalog_caller(script, now) {
            self.catalog.free_roam_kit_reads = self.catalog.free_roam_kit_reads.saturating_add(1);
            return self.profile.civilian;
        }
        if self.allows(0, script, probe, now) {
            self.profile.civilian
        } else {
            found
        }
    }
    // A variant query has no vehicle handle. Observe, never substitute here.
    pub fn observe_item(&mut self, kit: u32, item: u32, script: u32, probe: bool, now: u64) {
        if probe || now >= self.window.until || kit != self.profile.civilian {
            return;
        }
        if self.scope.allows(script, now) {
            self.catalog.shop_item = Some(item);
        } else if self.catalog_caller(script, now) {
            self.catalog.free_roam_item = Some(item);
        }
    }
    pub fn wanted(&mut self, level: u32, ped: usize, script: u32, probe: bool, now: u64) -> u32 {
        if (!self.scope.euroform || probe)
            && ped != 0
            && ped == self.ped
            && self.allows(2, script, probe, now)
        {
            0
        } else {
            level
        }
    }
    pub fn pursuit(
        &mut self,
        found: u8,
        ped: usize,
        args: (u32, u8),
        script: u32,
        probe: bool,
        now: u64,
    ) -> u8 {
        if (!self.scope.euroform || probe)
            && ped != 0
            && ped == self.ped
            && args == (1, 0)
            && self.allows(3, script, probe, now)
        {
            0
        } else {
            found
        }
    }
}
