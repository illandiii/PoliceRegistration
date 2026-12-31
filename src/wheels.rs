//! Fitted wheel records on game 1.0.2.1. All pairs below were checked
//! against the live vehicle item catalogue. "wheels" (975AC445) is a
//! position component. Never put a rim or a tyre in that slot.
pub const RIMS: u32 = 0x5FBD8E4D;
pub const TYRES: u32 = 0x85BE39BE;
pub const ROOFBAR: u32 = 0x3B15E7E2;
pub const VALIANT_BAR: u32 = 0x5D95D924;
pub const LAYOUT: u32 = 0x9377C44B;

// A layout is a recipe, not a fitted part. The installed 1.0.2.1
// catalogue expands CMN_MF_WHEEL_LAYOUT_01_FULL_COLOUR to these records.
// Check the actual surfaces so a selected layout is never mistaken for
// an empty one just because the parent hash is absent.
pub const FULL_COLOUR: u32 = 0x0F87719E;
pub const SURFACES: [u32; 18] = [
    0xB3749B39, 0xF1010AE0, 0x632B6F33, 0xCE34FE6B, 0x96E85435, 0x6F642B5A, 0x41504F3F, 0x88084838,
    0x76EA25FC, 0x6B020859, 0xAACE9DA3, 0xF50312CD, 0x4FD7AD01, 0x357978A1, 0xF8451DD4, 0x9F20AA3F,
    0x8A2D1486, 0x2B81A780,
];
pub const EXTRA_SURFACE: u32 = 0x5832B72F;
// Some seven-part colourways include one surface, alongside three
// finish types and three colours. Keep their detail when filling gaps.
pub const COLOUR_DETAIL: u32 = 0x34D218D4;
const DETAIL_INDEX: usize = 7; // 88084838
pub type Face = [u32; SURFACES.len()];
pub const BARE: Face = [0; SURFACES.len()];
pub const COLOURED: Face = [
    0x9DBF0777, 0x0F6F331D, 0x80A306CF, 0x78A686BB, 0x785D7AF9, 0xC37BFB6B, 0x19E54102, 0x2A99048E,
    0xBCF151CD, 0x674D1AA8, 0x89F88AB3, 0x5E7B5550, 0x670D140A, 0x721B6413, 0x582AE550, 0xBC9E52E4,
    0x2798DA69, 0x05F50F71,
];

pub const SLOTS: [u32; 14] = [
    RIMS, TYRES, 0x892F1B11, 0x17937B6A, 0x39D5E253, // style, tyre, tread, sidewall, size
    0xB4E0AA5F, 0x815F9AAD, 0xDB0D6047, // rim 1, 2, 3 finish types
    0x8AC08784, 0x5DEA4CAC, 0x838441F1, // rim 1, 2, 3 colours
    0x4FDCEC19, 0xDD63A61F, 0x37F76518, // rim 1, 2, 3 respray records
];
pub type Wheels = [u32; SLOTS.len()];
pub const EMPTY: Wheels = [0; SLOTS.len()];
pub const FACTORY: Wheels = [
    0x3074256E, 0x56544852, 0x8725995C, 0xB3EE1D37, 0x50CAF167, 0x502B23B2, 0x5F4312F0, 0xF805CC9D,
    0x9D6D6B4C, 0xBBDE1E93, 0x9AEAD1E9, 0x842B1B08, 0xE476E880, 0x184DD2F3,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    Road,
    Pay,
    Euroform,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub wheels: Wheels,
    pub layout: u32,
    pub face: Face,
    pub extra: u32,
    pub total: usize,
}

impl Reading {
    fn no_layout(self) -> bool {
        self.layout == 0
            && self.extra == 0
            && self
                .face
                .iter()
                .enumerate()
                .all(|(i, &id)| id == 0 || (i == DETAIL_INDEX && id == COLOUR_DETAIL))
    }

    // Older builds never sampled any of these layers. Only infer the
    // factory set for a severely incomplete, otherwise stock wheel with
    // independently verified Valiant equipment. Never infer a new tyre.
    fn stock_gap(self) -> bool {
        let w = self.wheels;
        self.layout == 0
            && self.face == BARE
            && self.extra == 0
            && (w[0] == FACTORY[0] || w[4] == FACTORY[4])
            && w[5..].iter().filter(|&&id| id == 0).count() >= 6
            && w.iter()
                .zip(FACTORY)
                .all(|(&id, stock)| id == 0 || id == stock)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Repair {
    pub items: Wheels,
    pub surface: Face,
    pub full_colour: bool,
}

#[derive(Clone, Copy)]
pub struct Guard {
    // No saved entity addresses. The caller ties this to one live handle
    // and one garage serial and discards it when either changes.
    before: Option<Reading>,
    pub area: Option<Area>,
    candidate: Option<Reading>,
    checked: bool,
    saw_rebuild: bool,
    leaving: bool,
    first_good: bool,
    pub queued: Repair,
}

impl Guard {
    pub const NEW: Self = Self {
        before: None,
        area: None,
        candidate: None,
        checked: false,
        saw_rebuild: false,
        leaving: false,
        first_good: false,
        queued: Repair {
            items: EMPTY,
            surface: BARE,
            full_colour: false,
        },
    };

    // Preserve a car observed just before Pay 'n' Spray issued its serial.
    // The sample itself cannot issue any requests.
    pub fn from_approach(before: Reading, area: Area) -> Self {
        Self {
            before: Some(before),
            area: Some(area),
            first_good: true,
            ..Self::NEW
        }
    }

    pub fn inside(&self) -> bool {
        matches!(self.area, Some(Area::Euroform | Area::Pay))
    }

    pub fn interrupt(&mut self) {
        self.candidate = None;
    }

    pub fn sample(
        &mut self,
        area: Option<Area>,
        settled: bool,
        signature: bool,
        factory_evidence: bool,
        now: Reading,
    ) -> Repair {
        let mut plan = Repair::default();
        let Some(zone) = area else {
            self.interrupt();
            return plan;
        };
        // One repair opportunity during the visit and one on return to
        // the road, in case the shop reassembles the car again on exit.
        let leaving = zone == Area::Road && self.inside();
        if self.area != Some(zone) && !leaving {
            if self.inside() {
                self.before = None;
            }
            self.area = Some(zone);
            self.checked = false;
            self.saw_rebuild = false;
            self.interrupt();
        }
        if leaving != self.leaving {
            self.leaving = leaving;
            self.checked = false;
            self.interrupt();
        }
        if !settled || !signature {
            if self.inside() && self.before.is_some() && !signature {
                self.saw_rebuild = true;
            }
            self.interrupt();
            return plan;
        }
        if !self.first_good {
            self.first_good = true;
            if factory_evidence && now.stock_gap() {
                let mut original = now;
                original.wheels[0] = FACTORY[0];
                original.wheels[5..].copy_from_slice(&FACTORY[5..]);
                self.before = Some(original);
                self.saw_rebuild = true;
            }
        }
        if self.before.is_none() || (!self.inside() && !self.saw_rebuild) {
            self.before = Some(now);
            return plan;
        }
        if self.candidate.replace(now) != Some(now) {
            return plan;
        }
        let old = self.before.unwrap_or(now);
        if !self.checked {
            let from = old.wheels;
            let to = now.wheels;
            let missing = |i: usize| from[i] != 0 && to[i] == 0;
            let lost_finish = (5..SLOTS.len()).filter(|&i| missing(i)).count();
            let changed = |i: usize| to[i] != 0 && to[i] != from[i];
            let replaced = changed(0) || (now.layout != 0 && now.layout != old.layout);
            // Do not fill the empty space during a normal preview, or
            // replace selected wheels, sizes, tyres or a new finish.
            let reset = self.saw_rebuild
                || lost_finish >= 3
                || (missing(0) && missing(1))
                || (missing(0) && old.total.saturating_sub(now.total) >= 8);
            if reset && !replaced && from[0] != 0 {
                for (i, request) in plan.items.iter_mut().enumerate() {
                    if !missing(i) || ((1..=3).contains(&i) && changed(1)) {
                        continue;
                    }
                    *request = from[i];
                }
            }
            if !replaced && now.extra == 0 && now.layout == 0 && old.extra == 0 {
                // Preserve an existing surface recipe first. Only use
                // colour fill on the original Floszen with no layout, in
                // response to a wheel reset or a new colour selection.
                let repainted = (8..SLOTS.len()).any(changed);
                let compatible = now
                    .face
                    .into_iter()
                    .zip(old.face)
                    .all(|(have, was)| have == 0 || have == was);
                if reset && old.face != BARE && from[0] != 0 && compatible {
                    for (i, item) in plan.surface.iter_mut().enumerate() {
                        if now.face[i] == 0 {
                            *item = old.face[i];
                        }
                    }
                }
                if old.no_layout()
                    && now.no_layout()
                    && from[0] == FACTORY[0]
                    && (to[0] == FACTORY[0] || plan.items[0] == FACTORY[0])
                    && (repainted || lost_finish >= 3 || plan.items[0] != 0)
                    && (8..11).all(|i| to[i] != 0 || plan.items[i] != 0)
                {
                    if now.face == BARE && plan.surface == BARE {
                        plan.full_colour = true;
                    } else {
                        for (i, item) in plan.surface.iter_mut().enumerate() {
                            if now.face[i] == 0 && *item == 0 {
                                *item = COLOURED[i];
                            }
                        }
                    }
                }
            }
            self.checked = plan != Repair::default();
        }
        if leaving || !self.inside() {
            self.before = Some(now);
            self.area = Some(Area::Road);
            self.saw_rebuild = false;
            self.leaving = false;
            self.interrupt();
        }
        plan
    }
}
