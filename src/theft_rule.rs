//! When an unregistered police vehicle brings the police. No game calls here.
use crate::valiant_rule::{EXEMPT_FROM_SIGHTING, NOT_WANTED};

/// The stock game gave two stars for taking the Valiant in every preserved
/// session from before this mod exempted it.
pub const STARS: u32 = 2;
/// Let the stock reaction, the stolen flag and the delivery serial come first.
pub const SETTLE: usize = 1500;
/// A serial that is not in the inventory must stay missing for this long.
pub const MISSING: usize = 3000;
/// After a load, wait until the save's vehicles have certainly arrived.
pub const LOADED: usize = 10_000;
/// Read the stars back this long after the report.
pub const READBACK: usize = 1500;

/// One definition of "registered" for the whole mod: the vehicle's serial
/// resolves to a record in the player's own inventory. The serial by itself
/// proves nothing, scripts also put one on parked story cars.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Registry {
    Owned,
    NoSerial,
    NotOwned,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    Registered,
    Mission,
    /// The game itself marked this vehicle as not wanted, as it does for
    /// garage deliveries and vehicles handed out by scripts.
    ExemptByGame,
    AlreadyWanted,
    PoliceOff,
    Settling,
    AtShop,
    OwnershipUnknown,
    StateUnknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// Ask again on a later tick.
    Wait(Why),
    /// Final for this vehicle.
    Leave(Why),
    /// Final for this vehicle: report the theft once.
    Report,
}

#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub registry: Registry,
    pub mission: Option<bool>,
    pub law: Option<u8>,
    pub shop: Option<bool>,
    pub stars: Option<u32>,
    /// Crimes ignored, wanted level disabled, or a cap below STARS.
    pub police_off: Option<bool>,
    pub loaded_for: usize,
    pub seated_for: usize,
    pub missing_for: usize,
}

/// Every unreadable fact means wait, never police. The order matters:
/// ownership wins over everything, and a vehicle first driven in a mission
/// stays excused after that mission ends.
pub fn judge(f: &Facts) -> Verdict {
    use Verdict::*;
    if f.registry == Registry::Owned {
        return Leave(Why::Registered);
    }
    match f.mission {
        Some(true) => return Leave(Why::Mission),
        None => return Wait(Why::StateUnknown),
        Some(false) => {}
    }
    if f.registry == Registry::Unknown {
        return Wait(Why::OwnershipUnknown);
    }
    let Some(law) = f.law else {
        return Wait(Why::StateUnknown);
    };
    if law & (EXEMPT_FROM_SIGHTING | NOT_WANTED) != 0 {
        return Leave(Why::ExemptByGame);
    }
    if f.loaded_for < LOADED
        || f.seated_for < SETTLE
        || (f.registry == Registry::NotOwned && f.missing_for < MISSING)
    {
        return Wait(Why::Settling);
    }
    match f.shop {
        Some(true) => return Wait(Why::AtShop),
        None => return Wait(Why::StateUnknown),
        Some(false) => {}
    }
    match (f.stars, f.police_off) {
        (Some(n), _) if n >= STARS => Leave(Why::AlreadyWanted),
        (_, Some(true)) => Leave(Why::PoliceOff),
        (Some(_), Some(false)) => Report,
        _ => Wait(Why::StateUnknown),
    }
}

/// Vehicles already judged. The 128-bit script handle includes a generation,
/// so another vehicle never inherits an entry.
#[derive(Clone, Copy)]
pub struct Judged {
    cars: [[u64; 2]; 32],
    next: usize,
}
impl Judged {
    pub const NEW: Self = Self {
        cars: [[0; 2]; 32],
        next: 0,
    };
    pub fn contains(&self, car: [u64; 2]) -> bool {
        car[0] != 0 && self.cars.contains(&car)
    }
    pub fn add(&mut self, car: [u64; 2]) {
        if car[0] != 0 && !self.contains(car) {
            self.cars[self.next] = car;
            self.next = (self.next + 1) % self.cars.len();
        }
    }
}

/// Points that lift the current score to the STARS threshold, as the stock
/// scripts compute them. The report stores them in 16 bits, and zero would
/// select the crime's own default instead.
pub fn points(threshold: i32, score: i32) -> Option<u16> {
    let n = threshold.checked_sub(score)?;
    (threshold > 0 && score >= 0 && (1..=i16::MAX as i32).contains(&n)).then_some(n as u16)
}

/// The script object REPORT_CRIME reads: an 8-byte object header, then the
/// fields. The command loads the coordinates with an aligned instruction, so
/// the fields must start on a 16-byte boundary.
#[repr(C, align(16))]
pub struct Crime([u8; 0xB0]);
const FIELDS: usize = 0x10;
/// The general crime the stock scripts report to give the player stars.
pub const SCRIPT_CRIME: u32 = 0xF4757C90;

impl Crime {
    pub fn new(ped: [u64; 2], points: u16) -> Self {
        let mut c = Self([0; 0xB0]);
        c.put(0x20, &SCRIPT_CRIME.to_le_bytes());
        c.put(0x24, &ped[0].to_le_bytes());
        c.put(0x2C, &ped[1].to_le_bytes());
        c.put(0x74, &points.to_le_bytes());
        c.put(0x84, &u32::MAX.to_le_bytes());
        // Same three flags as the stock scripts. 92 applies the points at
        // once, without it the crime waits for a witness.
        for flag in [0x8A, 0x8F, 0x92] {
            c.put(flag, &[1]);
        }
        c
    }
    fn put(&mut self, field: usize, bytes: &[u8]) {
        self.0[FIELDS + field..][..bytes.len()].copy_from_slice(bytes);
    }
    pub fn object(&self) -> *const u8 {
        self.0[FIELDS - 8..].as_ptr()
    }
}
