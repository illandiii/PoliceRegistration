//! Run the actual registration monitor, naming paths and spec transaction
//! against an in-memory VIper fixture. The separate gameplay_checks.py runs
//! actual native machine code for the parts that are simulated here.
#![allow(dead_code)]
extern crate alloc;
extern crate self as viper;
include!("host.rs");
#[path = "../src/names.rs"]
mod names;
#[path = "../src/traffic.rs"]
mod traffic;
const SIREN: u64 = 0x2BD8340A7E0612F6;
mod traffic_api {
    use super::*;
    pub fn supported(g: &Game) -> bool {
        g.supported && g.traffic_supported
    }
    pub unsafe fn listed(id: u32) -> bool {
        assert_eq!(id, 0x40001);
        LISTED.with(|v| v.get())
    }
    pub unsafe fn filtered(id: u32) -> bool {
        assert_eq!(id, 0x40001);
        false
    }
    pub unsafe fn on_road(id: u32) -> bool {
        assert_eq!(id, 0x40001);
        true
    }
    pub unsafe fn queue(id: u32, on: bool) {
        assert_eq!(id, 0x40001);
        QUEUED.with(|v| v.borrow_mut().push(on));
    }
}
#[path = "../src/policy.rs"]
mod policy;
#[path = "../src/registered.rs"]
mod registered;
#[path = "../src/tag_rule.rs"]
mod tag_rule;
#[path = "../src/theft.rs"]
mod theft;
#[path = "../src/theft_rule.rs"]
mod theft_rule;
#[path = "../src/valiant_rule.rs"]
mod valiant_rule;
#[path = "../src/wheels.rs"]
mod wheels;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use tag_rule::{CIVILIAN, POLICE};
use valiant_rule::{KEEP_SLOTS, MOD_SLOTS};
const CAR: [u64; 2] = [6, 19];
const ME: [u64; 2] = [1, 2];
const SERIAL: u32 = 1173273981;
const FIRST: u32 = 2110649197;
const SECOND: u32 = 1185678634;
const STOLEN: u64 = 0x14E9193CDDCCA2CF;
const SET_STOLEN: u64 = 0x200DA36593CD037E;
const EQUIPMENT: [u32; 4] = [0x290F4879, 0x89FF4ACF, 0x3DF45510, 0x6BB95519];
static NOW: AtomicU64 = AtomicU64::new(0);
// The engine's own state, for the one accessor that receives only a handle.
thread_local! {
    static HANDLE: Cell<[u64; 2]> = const { Cell::new(CAR) };
    static ENTRY: Cell<Option<[u64; 2]>> = const { Cell::new(None) };
    static LISTED: Cell<bool> = const {Cell::new(false)};
    static QUEUED: RefCell<Vec<bool>> = const {RefCell::new(Vec::new())};
    static LIVE_ID: Cell<Option<u32>> = const {Cell::new(Some(0x40001))};
    static LAW: Cell<u8> = const { Cell::new(0) };
}
struct Law;
impl Law {
    fn get(&self) -> u8 {
        LAW.with(|law| law.get())
    }
    fn set(&self, bits: u8) {
        LAW.with(|law| law.set(bits));
    }
}
fn car() -> [u64; 2] {
    HANDLE.with(|h| h.get())
}

mod host {
    pub fn cheats_allowed() -> bool {
        true
    }
    pub struct Mutex<T>(std::sync::Mutex<T>);
    impl<T> Mutex<T> {
        pub const fn new(value: T) -> Self {
            Self(std::sync::Mutex::new(value))
        }
        pub fn lock(&self) -> std::sync::MutexGuard<'_, T> {
            self.0.lock().unwrap()
        }
    }
}
mod __private {
    pub mod rt {
        pub mod sys {
            pub fn now_ms() -> u64 {
                crate::NOW.load(std::sync::atomic::Ordering::Relaxed)
            }
        }
    }
}
mod hooks {
    pub struct CallSite {
        pub call_rva: usize,
        pub original_rva: usize,
        pub replacement: *const (),
    }
    pub enum HookStatus {
        Installed,
    }
    pub fn game_base() -> usize {
        0x140000000
    }
    pub fn game_size() -> usize {
        0x0B06D000
    }
    pub fn redirect_with_tail_jumps(
        _: usize,
        _: usize,
        _: &[CallSite],
        _: &[()],
    ) -> Result<HookStatus, ()> {
        Err(())
    }
    pub fn restore_branch_sites(_: usize, _: usize, _: &[CallSite], _: &[()]) -> Result<usize, ()> {
        Err(())
    }
}
mod shop_filter {
    use super::*;
    pub fn under_script_lock<T>(g: &Game, f: impl Fn() -> T) -> Result<T> {
        if !g.script {
            return Err(Error::NotFound);
        }
        assert!(!g.locked.replace(true));
        let result = f();
        g.locked.set(false);
        Ok(result)
    }
}
mod shop {
    use super::*;
    pub fn variant(g: &Game, kit: u32) -> Option<u32> {
        assert_eq!(kit, CIVILIAN);
        g.variant
    }
    pub fn fitted(g: &Game, h: ScriptHandle) -> Option<u32> {
        assert_eq!(h.0, car());
        Some(g.kit.get())
    }
}
mod glass {
    use super::*;
    pub static ACTIVE: AtomicU64 = AtomicU64::new(0);
    pub fn watch(id: u32, parts: &[u32]) -> bool {
        assert!(parts.contains(&0xA54C4888));
        ACTIVE.swap(id.into(), Ordering::Relaxed) != u64::from(id)
    }
    pub fn clear() {
        ACTIVE.store(0, Ordering::Relaxed);
    }
}
mod vehicle_api {
    use super::*;
    use valiant_rule::Owned;
    pub const IS_POLICE: u64 = 0x1A222320871FDED3;
    pub const INFLUENCE: u64 = 0x02AFE25D3E7BD0BF;
    pub const WANTED: u64 = 0x61DEA2C9752A9062;
    pub const REPORT_CRIME: u64 = 0xF787567009FC7988;
    pub const STAR_THRESHOLD: u64 = 0x708270F8E4E5C4CA;
    pub const WANTED_SCORE: u64 = 0xB7E09B7422A029FE;
    pub const WANTED_OFF: u64 = 0x607BEC74A4846816;
    pub const IN_VEHICLE: u64 = 0xE2DA35F466854298;
    pub fn valiant_at_entry(handle: [u64; 2]) -> bool {
        ENTRY.with(|v| v.get() == Some(handle))
    }
    pub fn live_id(handle: [u64; 2]) -> Option<u32> {
        if handle != car() {
            return None;
        }
        LIVE_ID.with(|v| v.get())
    }
    pub fn supported(g: &Game) -> bool {
        g.supported
    }
    pub fn reaction_supported(g: &Game) -> bool {
        g.supported && g.reaction
    }
    pub fn inventory_ready(g: &Game) -> bool {
        g.script && g.inventory
    }
    pub fn on_mission(g: &Game) -> Option<bool> {
        g.mission
    }
    pub fn mission_signs(g: &Game) -> Option<(bool, bool)> {
        g.mission.map(|on| (on, on))
    }
    pub fn law_bits_of(car: [u64; 2]) -> Option<u8> {
        assert_eq!(car, HANDLE.with(|h| h.get()));
        LAW.with(|law| Some(law.get()))
    }
    pub fn service_zone(g: &Game) -> Option<wheels::Area> {
        g.near.map(|near| {
            if !near {
                wheels::Area::Road
            } else if g.pay {
                wheels::Area::Pay
            } else {
                wheels::Area::Euroform
            }
        })
    }
    pub struct Vehicle<'a>(&'a Game);
    impl<'a> Vehicle<'a> {
        pub unsafe fn resolve(g: &'a Game, o: Owned) -> Option<Self> {
            assert!(g.locked.get());
            assert_eq!(g.model, policy::TEMPESTA);
            assert!(g.driving);
            (names::confirmed(g, o) && names::same_serial(g, o) && g.live.get()).then_some(Self(g))
        }
        pub fn entity_id(&self) -> u32 {
            assert!(self.0.locked.get());
            assert_eq!(self.kit(), CIVILIAN);
            0x40001
        }
        pub fn request_materials(&self, car: [u64; 2]) {
            let g = self.0;
            assert!(g.locked.get() && self.still_live(car) && self.settled());
            assert_eq!(self.kit(), CIVILIAN);
            g.refreshes.set(g.refreshes.get() + 1);
        }
        pub fn kit(&self) -> u32 {
            self.0.kit.get()
        }
        pub fn settled(&self) -> bool {
            !self.0.pending
        }
        pub fn refill(&self, g: &Game, h: ScriptHandle, slot: u32, part: u32) -> bool {
            assert!(g.locked.get() && self.still_live(h.0));
            assert_eq!(self.kit(), CIVILIAN);
            assert!(self.settled());
            if !wheels::SLOTS.contains(&slot)
                && !wheels::SURFACES.contains(&slot)
                && slot != wheels::LAYOUT
            {
                assert_eq!(g.near, Some(false));
            }
            assert_eq!(item(g, h, slot).unwrap(), 0);
            assert!(
                KEEP_SLOTS.contains(&slot)
                    || wheels::SLOTS.contains(&slot)
                    || wheels::SURFACES.contains(&slot)
            );
            assert_ne!(slot, 0x975AC445);
            g.refills.borrow_mut().push((slot, part));
            if part == wheels::FULL_COLOUR {
                assert_eq!(slot, wheels::LAYOUT);
                for (slot, item) in wheels::SURFACES.into_iter().zip(wheels::COLOURED) {
                    assert!(g.slots.borrow_mut().insert(slot, item).is_none());
                }
            } else {
                g.slots.borrow_mut().insert(slot, part);
            }
            true
        }
        pub fn catalog(&self, g: &Game) {
            assert_eq!(self.kit(), CIVILIAN);
            assert!(g.locked.get());
            g.probes.set(g.probes.get() + 1);
        }
        pub fn law_bits(&self) -> Option<u8> {
            Some(self.0.law.get())
        }
        pub fn presets(&self) -> Option<[u32; 2]> {
            Some([0xAA5C6802, self.0.preset])
        }
        pub fn parts(&self) -> Option<Vec<u32>> {
            let g = self.0;
            let mut list = vec![0xA54C4888];
            list.extend(g.slots.borrow().values().copied());
            if g.corrupt && self.kit() == CIVILIAN {
                list[0] = 0;
            }
            Some(list)
        }
        pub fn still_live(&self, car: [u64; 2]) -> bool {
            car == crate::car() && self.0.live.get()
        }
        pub unsafe fn switch(&self, from: u32, to: u32) -> bool {
            let g = self.0;
            assert!(g.locked.get() && g.live.get());
            assert_eq!(self.kit(), from);
            assert_eq!(g.variant, Some(tag_rule::TEMPESTA_ITEM));
            assert_ne!(g.decor.borrow()[&SERIAL], 0);
            assert_eq!(g.law.get() & 0x4c, 0x44);
            g.switches.borrow_mut().push((from, to));
            g.kit.set(to);
            if g.disappear {
                g.live.set(false);
            }
            true
        }
    }
}

struct Game {
    model: u64,
    preset: u32,
    kit: Cell<u32>,
    driving: bool,
    seated: bool,
    cutscene: bool,
    loaded: bool,
    live: Cell<bool>,
    law: Law,
    stars: Cell<u32>,
    score: Cell<i32>,
    cap: u32,
    crimes: RefCell<Vec<(u16, u32)>>,
    refuse_crimes: bool,
    refuse_stars: bool,
    set_stars: Cell<usize>,
    mission: Option<bool>,
    inventory: bool,
    entering: bool,
    ignored: bool,
    wanted_off: bool,
    reaction: bool,
    decor: RefCell<BTreeMap<u32, u32>>,
    slots: RefCell<BTreeMap<u32, u32>>,
    switches: RefCell<Vec<(u32, u32)>>,
    setters: RefCell<Vec<u64>>,
    variant: Option<u32>,
    script: bool,
    locked: Cell<bool>,
    supported: bool,
    probes: Cell<usize>,
    refreshes: Cell<usize>,
    pending: bool,
    near: Option<bool>,
    pay: bool,
    refills: RefCell<Vec<(u32, u32)>>,
    corrupt: bool,
    disappear: bool,
    label: u32,
    text: RefCell<String>,
    alternate: RefCell<Option<String>>,
    lights: bool,
    traffic_supported: bool,
    synced: bool,
    tag: bool,
}
// Score needed for a level. The mod must ask, never assume these.
const TWO_STARS: i32 = 180;
fn threshold(level: u32) -> i32 {
    [0, 60, TWO_STARS, 550, 1200, 2400, 3800][level as usize]
}
impl Game {
    fn new() -> Self {
        LAW.with(|law| law.set(0x80));
        HANDLE.with(|h| h.set(CAR));
        Self {
            model: policy::TEMPESTA,
            preset: policy::REGISTERED_PRESET,
            kit: Cell::new(POLICE),
            driving: true,
            seated: true,
            cutscene: false,
            loaded: true,
            live: Cell::new(true),
            law: Law,
            stars: Cell::new(2),
            score: Cell::new(TWO_STARS),
            cap: 6,
            crimes: RefCell::default(),
            refuse_crimes: false,
            refuse_stars: false,
            set_stars: Cell::new(0),
            mission: Some(false),
            inventory: true,
            entering: false,
            ignored: false,
            wanted_off: false,
            reaction: true,
            decor: RefCell::new(BTreeMap::from([(SERIAL, 55), (FIRST, 0), (SECOND, 0)])),
            slots: RefCell::new(BTreeMap::from([
                (KEEP_SLOTS[0], 0x37691CAD),
                (KEEP_SLOTS[2], 0x3074256E),
                (KEEP_SLOTS[4], 0x56544852),
                (KEEP_SLOTS[8], 0xE98F6CA0),
                (KEEP_SLOTS[9], 0xECEABCD5),
                (KEEP_SLOTS[10], 0x5D95D924),
                (MOD_SLOTS[0], 0x11111111),
                (MOD_SLOTS[2], 0x3D6B5B2B),
            ])),
            switches: RefCell::default(),
            setters: RefCell::default(),
            variant: Some(tag_rule::TEMPESTA_ITEM),
            script: true,
            locked: Cell::new(false),
            supported: true,
            probes: Cell::new(0),
            refreshes: Cell::new(0),
            pending: false,
            near: Some(false),
            pay: false,
            refills: RefCell::default(),
            corrupt: false,
            disappear: false,
            label: policy::VALIANT_LABEL,
            text: RefCell::new("Tempesta Valiant".into()),
            alternate: RefCell::new(None),
            lights: false,
            traffic_supported: true,
            synced: true,
            tag: true,
        }
    }
    fn tick(&self) {
        self.advance(1200);
    }
    // The same calls and order as the timer in lib.rs.
    fn advance(&self, ms: u64) {
        NOW.fetch_add(ms, Ordering::Relaxed);
        names::monitor(self);
        theft::monitor(self);
        assert!(!self.locked.get());
    }
    /// Run for this long at the real 250 ms rate.
    fn drive(&self, seconds: u64) {
        for _ in 0..seconds * 4 {
            self.advance(250);
        }
    }
    fn lose_stars(&self) {
        self.stars.set(0);
        self.score.set(0);
    }
    fn max_wanted_level(&self) -> u32 {
        self.cap
    }
    fn cutscene_active(&self) -> bool {
        self.cutscene
    }
    fn scripts(&self) -> Vec<()> {
        if self.script {
            vec![()]
        } else {
            vec![]
        }
    }
    fn player(&self) -> Result<Ped<'_>> {
        self.loaded.then_some(Ped(self, ME)).ok_or(Error::NotFound)
    }
    fn vehicle_from_handle(&self, h: ScriptHandle) -> Option<Car<'_>> {
        (h.0 == car() && self.live.get()).then_some(Car(self))
    }
    fn text(&self, key: u32) -> Option<String> {
        if key == policy::MODEL_NAME {
            return Some("Tempesta".into());
        }
        if key == policy::VALIANT_LABELS[1] && self.alternate.borrow().is_some() {
            return self.alternate.borrow().clone();
        }
        (key != 0 && key == self.label).then(|| self.text.borrow().clone())
    }
    fn command_handler(&self, h: u64) -> Option<usize> {
        // Make live query redirection unavailable. Naming still gets to
        // supply the decor and must not block law or kit changes.
        match h {
            0x8BA6C1B45C849525 => Some(hooks::game_base() + 0x044BDC40),
            0x9C2D28FB1F9C1F71 => Some(hooks::game_base() + 0x04465620),
            _ => None,
        }
    }
    unsafe fn call_by_hash(&self, cmd: u64, args: &commands::Args, len: u32) -> Option<Reply> {
        let a = &args.0;
        if matches!(
            cmd,
            vehicle_api::WANTED_SCORE | vehicle_api::WANTED_OFF | vehicle_api::IN_VEHICLE
        ) {
            assert_eq!(a[..2], ME, "ped command given a vehicle");
        } else if !matches!(
            cmd,
            0x8BA6C1B45C849525
                | 0x3F960D8D8DCAAD87
                | 0x9C2D28FB1F9C1F71
                | vehicle_api::STAR_THRESHOLD
                | vehicle_api::REPORT_CRIME
        ) {
            assert_eq!(a[..2], car());
        }
        let result = match cmd {
            // Access flags of the vehicle. Drivers never read them.
            0x33E332430C7D36D3 | 0xD9CCAFF54577E7DE => {
                panic!("the traffic request must not touch vehicle flags")
            }
            names::PRESET => {
                assert_eq!(a[2], 1);
                self.preset
            }
            0x987CB4E695EEC1BF => policy::MODEL_NAME,
            0x8BA6C1B45C849525 => self.text(a[0] as u32).is_some() as u32,
            0x9C2D28FB1F9C1F71 => {
                assert_eq!(a[0] as u32, self.decor.borrow()[&SERIAL]);
                // Without a loaded list the game says "not found" too.
                let found = self.synced && self.inventory;
                if found {
                    (a[1] as *mut u64).write(5);
                }
                found as u32
            }
            vehicle_api::IN_VEHICLE => {
                // First flag: also true while the ped is still getting in.
                assert_eq!(a.len(), 5);
                (self.seated && !self.entering || self.entering && a[2] != 0) as u32
            }
            vehicle_api::WANTED_OFF => self.wanted_off as u32,
            vehicle_api::WANTED_SCORE => self.score.get() as u32,
            vehicle_api::STAR_THRESHOLD => threshold(a[0] as u32) as u32,
            vehicle_api::REPORT_CRIME => {
                assert!(self.locked.get());
                assert_eq!((len, a.len()), (0, 1));
                self.crime(a[0] as *const u8);
                return Some(Reply(0));
            }
            0x3F960D8D8DCAAD87 => {
                assert_eq!(a[1], 3);
                1
            }
            0xCB9B2320262E3240 => self.decor.borrow().contains_key(&(a[2] as u32)) as u32,
            0x889D0264BB249D8D => self.decor.borrow()[&(a[2] as u32)],
            0xAD59F6F01770B280 => {
                assert_eq!(a[2] as u32, FIRST);
                self.decor.borrow_mut().insert(FIRST, a[3] as u32);
                1
            }
            vehicle_api::INFLUENCE | vehicle_api::WANTED | SET_STOLEN => {
                assert!(self.locked.get());
                assert_eq!(len, 0);
                assert_eq!(a[2..], [0]);
                self.setters.borrow_mut().push(cmd);
                let before = self.law.get();
                self.law.set(match cmd {
                    vehicle_api::INFLUENCE => before | 0x40,
                    vehicle_api::WANTED => before | 4,
                    SET_STOLEN => before & !8,
                    _ => unreachable!(),
                });
                return Some(Reply(0));
            }
            _ => panic!("unrecognized game mutation or query {cmd:016X}"),
        };
        assert_eq!(len, 1);
        Some(Reply(result))
    }
}
impl Game {
    // Reads the object like 05BB2D70 does: header, then fields at + 8.
    unsafe fn crime(&self, object: *const u8) {
        let at = |field: usize| unsafe { object.add(8 + field) };
        // vmovaps on the coordinates faults on any other alignment.
        assert_eq!(at(0x10) as usize % 16, 0, "aligned load would crash");
        let word = |field| unsafe { at(field).cast::<u32>().read_unaligned() };
        let ped = unsafe { at(0x24).cast::<[u64; 2]>().read_unaligned() };
        assert_eq!(ped, ME, "the criminal must be the player");
        let points = unsafe { at(0x74).cast::<u16>().read_unaligned() };
        assert_ne!(points, 0, "zero would select the crime's default score");
        // No victim, vehicle, witness or explicit position.
        for field in [
            0x10, 0x14, 0x18, 0x34, 0x3C, 0x44, 0x4C, 0x54, 0x5C, 0x64, 0x68, 0x6C,
        ] {
            assert_eq!(word(field), 0);
        }
        assert_eq!(word(0x84), u32::MAX);
        self.crimes.borrow_mut().push((points, word(0x20)));
        let at_once = unsafe { *at(0x92) } == 1;
        if self.refuse_crimes || !at_once || self.ignored || self.wanted_off {
            return;
        }
        self.score.set(self.score.get() + i32::from(points));
        let level = (0..=self.cap)
            .rev()
            .find(|&n| self.score.get() >= threshold(n));
        self.stars.set(level.unwrap());
    }
}
struct Ped<'a>(&'a Game, [u64; 2]);
impl<'a> Ped<'a> {
    fn vehicle(&self) -> Result<Option<Car<'a>>> {
        Ok(self.0.seated.then_some(Car(self.0)))
    }
    fn entity(&self) -> Entity {
        Entity(self.1)
    }
    fn wanted_level(&self) -> Result<u32> {
        Ok(self.0.stars.get())
    }
    fn ignored_by_police(&self) -> Result<bool> {
        Ok(self.0.ignored)
    }
    fn set_wanted_level(&self, level: u32) -> Result<()> {
        self.0.set_stars.set(self.0.set_stars.get() + 1);
        if !self.0.refuse_stars {
            self.0.stars.set(level);
            self.0.score.set(threshold(level));
        }
        Ok(())
    }
}
struct Car<'a>(&'a Game);
struct Part {
    hash: u32,
}
struct Model(u64);
impl Model {
    fn hash(&self) -> u64 {
        self.0
    }
}
impl<'a> Car<'a> {
    fn model(&self) -> Result<Model> {
        Ok(Model(self.0.model))
    }
    fn entity(&self) -> Entity {
        Entity(car())
    }
    fn driver(&self) -> Result<Option<Ped<'a>>> {
        Ok(self.0.driving.then_some(Ped(self.0, ME)))
    }
    fn custom_items(&self) -> Result<Vec<Part>> {
        Ok(self
            .0
            .slots
            .borrow()
            .values()
            .map(|&hash| Part { hash })
            .collect())
    }
}
struct Entity([u64; 2]);
impl Entity {
    fn handle(&self) -> Result<ScriptHandle> {
        Ok(ScriptHandle(self.0))
    }
}
fn flag(g: &Game, h: ScriptHandle, cmd: u64) -> Result<bool> {
    assert_eq!(h.0, car());
    match cmd {
        STOLEN => Ok(g.law.get() & 8 != 0),
        SIREN => Ok(g.lights),
        vehicle_api::IS_POLICE => Ok(g.tag),
        _ => panic!("unexpected flag {cmd:016X}"),
    }
}
fn item(g: &Game, h: ScriptHandle, slot: u32) -> Result<u32> {
    assert_eq!(h.0, car());
    Ok(*g.slots.borrow().get(&slot).unwrap_or(&0))
}

mod scenarios {
    use super::*;
    static SESSION: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn run(scenario: impl FnOnce(&mut Game)) {
        let _guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        ENTRY.with(|v| v.set(None));
        LISTED.with(|v| v.set(false));
        LIVE_ID.with(|v| v.set(Some(0x40001)));
        QUEUED.with(|v| v.borrow_mut().clear());
        let mut game = Game::new();
        names::unload(&game).unwrap();
        theft::reset();
        scenario(&mut game);
        names::unload(&game).unwrap();
    }

    fn queued() -> Vec<bool> {
        QUEUED.with(|v| v.borrow().clone())
    }

    #[test]
    fn valiant_lights_restore_traffic_without_changing_law_or_kit() {
        run(|g| {
            g.tag = false;
            g.tick();
            let original = g.slots.borrow().clone();
            let law = g.law.get();
            let commands = g.setters.borrow().clone();
            assert!(queued().is_empty());
            g.lights = true;
            g.advance(250);
            assert_eq!(queued(), [true]);
            g.advance(250); // game has not yet run the deferred request
            assert_eq!(queued(), [true]);
            LISTED.with(|v| v.set(true));
            g.drive(6);
            assert_eq!(queued(), [true]);
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(g.law.get(), law);
            assert_eq!(*g.setters.borrow(), commands);
            assert_eq!(g.stars.get(), 2);
            assert!(g.crimes.borrow().is_empty());
            assert_eq!(*g.slots.borrow(), original);
            // Rebuilding a car may clear the list.
            LISTED.with(|v| v.set(false));
            g.advance(250);
            assert_eq!(queued(), [true, true]);
            g.lights = false;
            g.drive(3);
            assert_eq!(queued(), [true, true, false]);
        });
    }

    #[test]
    fn a_dropped_entry_is_requested_again_at_once_but_a_refused_one_is_not_spammed() {
        run(|g| {
            g.lights = true;
            g.advance(250);
            LISTED.with(|v| v.set(true));
            g.advance(250);
            // A quick off/on of the siren key drops the entry between ticks.
            for n in 2..6 {
                LISTED.with(|v| v.set(false));
                g.advance(250);
                assert_eq!(queued().len(), n);
                LISTED.with(|v| v.set(true));
                g.advance(250);
            }
            // The game's list holds four cars. While it is full, one request
            // a second is enough.
            LISTED.with(|v| v.set(false));
            let before = queued().len();
            g.drive(5);
            assert_eq!(queued().len() - before, 5);
            assert!(queued().iter().all(|on| *on));
        });
    }

    #[test]
    fn right_of_way_works_in_missions_like_a_stock_patrol_car() {
        for mission in [Some(true), Some(false), None] {
            run(|g| {
                g.mission = mission;
                g.lights = true;
                g.advance(250);
                assert_eq!(queued(), [true], "{mission:?}");
                LISTED.with(|v| v.set(true));
                // Starting or ending a mission leaves the request alone.
                g.mission = Some(mission != Some(true));
                g.drive(3);
                assert_eq!(queued(), [true]);
                g.lights = false;
                g.advance(250);
                assert_eq!(queued(), [true, false]);
            });
        }
    }

    #[test]
    fn native_traffic_entry_is_never_claimed_or_removed() {
        run(|g| {
            LISTED.with(|v| v.set(true));
            g.lights = true;
            g.drive(4);
            g.lights = false;
            g.tick();
            assert!(queued().is_empty());
            g.lights = true;
            g.drive(3);
            g.seated = false;
            g.tick();
            assert!(queued().is_empty());
        });
    }

    #[test]
    fn lights_require_verified_driver_and_equipment() {
        for case in 0..9 {
            run(|g| {
                g.lights = true;
                match case {
                    0 => g.seated = false,
                    1 => g.driving = false,
                    2 => g.cutscene = true,
                    3 => g.synced = false,
                    4 => g.traffic_supported = false,
                    5 => {
                        g.slots.borrow_mut().remove(&wheels::ROOFBAR);
                    }
                    6 => {
                        g.slots.borrow_mut().remove(&EQUIPMENT[3]);
                    }
                    7 => g.model = 0xE72C86983FEF4C16,
                    _ => g.script = false,
                }
                g.drive(2);
                assert!(queued().is_empty(), "case {case}");
            });
        }
    }

    #[test]
    fn traffic_discards_reused_handles_and_releases_on_exit() {
        for case in 0..5 {
            run(|g| {
                g.lights = true;
                g.tick();
                assert_eq!(queued(), [true]);
                g.lights = false;
                match case {
                    0 => {
                        LIVE_ID.with(|v| v.set(Some(0x440001)));
                    }
                    1 => {
                        g.decor.borrow_mut().insert(SERIAL, 56);
                    }
                    2 => g.seated = false,
                    3 => g.cutscene = true,
                    _ => {
                        names::unload(g).unwrap();
                    }
                }
                g.tick();
                if case < 2 {
                    assert_eq!(queued(), [true]);
                } else {
                    assert_eq!(queued(), [true, false]);
                }
            });
        }
    }

    fn factory(g: &Game) {
        let mut slots = g.slots.borrow_mut();
        slots.extend(wheels::SLOTS.into_iter().zip(wheels::FACTORY));
        slots.insert(0x57F3C1F7, policy::VALIANT_PART);
        slots.insert(0x975AC445, 0xDEAD0123); // wheel position, never a rim
        let mut n = 0;
        while slots.len() < 125 {
            slots.insert(0x100000 + n, 0x200000 + n);
            n += 1;
        }
    }

    #[test]
    fn glass_needs_a_confirmed_driver_and_kit_and_clears_on_exit_or_serial_loss() {
        run(|g| {
            let active = || glass::ACTIVE.load(Ordering::Relaxed);
            g.decor.borrow_mut().remove(&SERIAL);
            g.tick();
            assert_eq!(active(), 0);
            g.decor.borrow_mut().insert(SERIAL, 55);
            g.variant = None;
            g.tick();
            assert_eq!(active(), 0);
            g.variant = Some(tag_rule::TEMPESTA_ITEM);
            g.tick();
            assert_eq!(active(), 0x40001);
            g.seated = false;
            g.tick();
            assert_eq!(active(), 0);
            g.seated = true;
            g.tick();
            assert_eq!(active(), 0x40001);
            g.decor.borrow_mut().remove(&SERIAL);
            g.tick();
            assert_eq!(active(), 0);
        });
    }

    fn drop_wheels(g: &Game) {
        let mut slots = g.slots.borrow_mut();
        for key in wheels::SLOTS {
            slots.remove(&key);
        }
    }

    fn check_factory(g: &Game) {
        for (key, part) in wheels::SLOTS.into_iter().zip(wheels::FACTORY) {
            assert_eq!(
                g.slots.borrow().get(&key),
                Some(&part),
                "wheel slot {key:08X}"
            );
        }
        assert_eq!(g.slots.borrow()[&0x975AC445], 0xDEAD0123);
        assert_eq!(g.slots.borrow()[&wheels::ROOFBAR], wheels::VALIANT_BAR);
        assert_eq!(g.slots.borrow()[&KEEP_SLOTS[0]], 0x37691CAD);
        assert_eq!(g.slots.borrow()[&KEEP_SLOTS[8]], policy::POLICE_SOUND);
    }

    #[test]
    fn delivered_glass_refreshes_once_and_does_not_refit_a_single_part() {
        run(|g| {
            g.kit.set(CIVILIAN);
            for (index, id) in [
                (3, 0x951D9C0C),
                (4, 0xDE6C6DB6),
                (5, 0x83F17461),
                (7, 0x19F49B7B),
                (8, 0x01BC9C32),
                (9, 0xC7962957),
            ] {
                g.slots.borrow_mut().insert(MOD_SLOTS[index], id);
            }
            let original = g.slots.borrow().clone();
            for _ in 0..5 {
                g.tick();
            }
            assert_eq!(g.refreshes.get(), 1);
            assert_eq!(*g.slots.borrow(), original);
            assert!(g.switches.borrow().is_empty() && g.refills.borrow().is_empty());
            g.seated = false;
            g.tick();
            g.seated = true;
            g.tick();
            assert_eq!(g.refreshes.get(), 2);
            g.seated = false;
            g.tick();
            g.seated = true;
            g.slots.borrow_mut().remove(&MOD_SLOTS[8]);
            g.tick();
            assert_eq!(g.refreshes.get(), 2);
        });
    }

    #[test]
    fn shop_rebuild_with_log_counts_recovers_before_exit_and_without_purchase() {
        for pay in [true, false] {
            run(|g| {
                factory(g);
                g.pay = pay;
                g.near = Some(true);
                g.tick();
                assert_eq!(g.slots.borrow().len() + 1, 126);
                let before = g.slots.borrow().clone();
                g.slots.borrow_mut().remove(&KEEP_SLOTS[0]);
                for i in 0..12 {
                    g.slots.borrow_mut().insert(0x300000 + i, 0x400000 + i);
                }
                assert_eq!(g.slots.borrow().len() + 1, 137);
                g.tick();
                *g.slots.borrow_mut() = before;
                drop_wheels(g);
                g.slots.borrow_mut().remove(&0x100000);
                assert_eq!(g.slots.borrow().len() + 1, 111);
                g.pending = true;
                g.tick();
                g.tick();
                g.pending = false;
                g.tick();
                assert!(g.refills.borrow().is_empty());
                g.tick();
                check_factory(g);
                for (slot, part) in wheels::SURFACES.into_iter().zip(wheels::COLOURED) {
                    assert_eq!(g.slots.borrow()[&slot], part);
                }
                for _ in 0..6 {
                    g.tick();
                }
                assert_eq!(g.refills.borrow().len(), 15);
                assert!(!g.slots.borrow().contains_key(&0x100000));
                assert_eq!(g.stars.get(), 2);
            });
        }
    }

    #[test]
    fn unregistered_pay_approach_is_read_only_until_this_car_gets_its_serial() {
        run(|g| {
            factory(g);
            g.pay = true;
            g.near = Some(true);
            g.decor.borrow_mut().remove(&SERIAL);
            g.tick();
            drop_wheels(g);
            g.tick();
            g.tick();
            assert!(g.switches.borrow().is_empty());
            assert!(g.refills.borrow().is_empty());
            assert!(g.setters.borrow().is_empty());
            g.decor.borrow_mut().insert(SERIAL, 555);
            g.tick();
            g.tick();
            check_factory(g);
        })
    }

    #[test]
    fn candidate_invalidated_by_changing_preview_or_missing_position() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            g.tick();
            drop_wheels(g);
            g.tick();
            g.near = None;
            g.tick();
            g.near = Some(true);
            g.tick();
            g.slots.borrow_mut().insert(wheels::RIMS, 0x07725957);
            for _ in 0..3 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
            assert_eq!(g.slots.borrow()[&wheels::RIMS], 0x07725957);
        });
    }

    #[test]
    fn paint_changes_use_the_face_and_keep_the_players_colour() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            g.tick();
            g.slots.borrow_mut().insert(wheels::SLOTS[8], 0x1234ABCD);
            g.tick();
            // Cancel before the second reading.
            g.slots
                .borrow_mut()
                .insert(wheels::SLOTS[8], wheels::FACTORY[8]);
            g.tick();
            g.tick();
            assert!(g.refills.borrow().is_empty());
            for i in 8..11 {
                g.slots
                    .borrow_mut()
                    .insert(wheels::SLOTS[i], 0x12340000 + i as u32);
            }
            g.tick();
            g.tick();
            g.tick();
            assert_eq!(
                g.refills.borrow().as_slice(),
                &[(wheels::LAYOUT, wheels::FULL_COLOUR)]
            );
            for i in 8..11 {
                assert_eq!(g.slots.borrow()[&wheels::SLOTS[i]], 0x12340000 + i as u32);
            }
        })
    }

    #[test]
    fn colourway_with_a_single_surface_keeps_its_detail_and_fills_the_other_seventeen() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            g.tick();
            let colourway = [
                (5, 0x6C59D549),
                (6, 0xC65B24B0),
                (7, 0x158F6880),
                (8, 0xBEB0AEEB),
                (9, 0xB55F027F),
                (10, 0xC446A843),
            ];
            for (i, id) in colourway {
                g.slots.borrow_mut().insert(wheels::SLOTS[i], id);
            }
            g.slots
                .borrow_mut()
                .insert(0x88084838, wheels::COLOUR_DETAIL);
            for _ in 0..4 {
                g.tick();
            }
            assert_eq!(g.refills.borrow().len(), 17);
            for (i, id) in colourway {
                assert_eq!(g.slots.borrow()[&wheels::SLOTS[i]], id);
            }
            for (slot, part) in wheels::SURFACES.into_iter().zip(wheels::COLOURED) {
                let expected = if slot == 0x88084838 {
                    wheels::COLOUR_DETAIL
                } else {
                    part
                };
                assert_eq!(g.slots.borrow()[&slot], expected);
            }
        });
    }

    #[test]
    fn recover_partial_surface_loss_only_when_the_remaining_layout_still_matches() {
        for changed in [true, false] {
            run(|g| {
                factory(g);
                g.near = Some(true);
                g.slots
                    .borrow_mut()
                    .extend(wheels::SURFACES.into_iter().zip(wheels::COLOURED));
                g.tick();
                g.slots.borrow_mut().remove(&KEEP_SLOTS[0]);
                g.tick();
                g.slots
                    .borrow_mut()
                    .insert(KEEP_SLOTS[0], policy::VALIANT_TRIM[1]);
                for &slot in &wheels::SURFACES[4..] {
                    g.slots.borrow_mut().remove(&slot);
                }
                if changed {
                    g.slots.borrow_mut().insert(wheels::SURFACES[0], 0x87654321);
                }
                for _ in 0..4 {
                    g.tick();
                }
                if changed {
                    assert!(g.refills.borrow().is_empty());
                    assert_eq!(g.slots.borrow()[&wheels::SURFACES[0]], 0x87654321);
                } else {
                    assert_eq!(g.refills.borrow().len(), 14);
                    for (slot, part) in wheels::SURFACES.into_iter().zip(wheels::COLOURED) {
                        assert_eq!(g.slots.borrow()[&slot], part);
                    }
                }
            });
        }
    }

    #[test]
    fn a_respray_only_updates_surfaces_and_keeps_all_three_respray_channels() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            g.tick();
            let phantom = [0x617DBD98, 0x5D8C1F93, 0x7164E020];
            g.slots
                .borrow_mut()
                .extend(wheels::SLOTS[11..].iter().copied().zip(phantom));
            for _ in 0..4 {
                g.tick();
            }
            assert_eq!(
                g.refills.borrow().as_slice(),
                &[(wheels::LAYOUT, wheels::FULL_COLOUR)]
            );
            for (slot, part) in wheels::SLOTS[11..].iter().zip(phantom) {
                assert_eq!(g.slots.borrow()[slot], part);
            }
        })
    }

    #[test]
    fn surface_recipe_and_individual_surface_choices_take_priority() {
        for key in [wheels::LAYOUT, wheels::SURFACES[3], wheels::EXTRA_SURFACE] {
            run(|g| {
                factory(g);
                g.near = Some(true);
                g.tick();
                g.slots.borrow_mut().insert(key, 0x89012345);
                g.slots.borrow_mut().insert(wheels::SLOTS[10], 0xCB001234);
                for _ in 0..4 {
                    g.tick();
                }
                assert!(g.refills.borrow().is_empty());
                assert_eq!(g.slots.borrow()[&key], 0x89012345);
                assert_eq!(g.slots.borrow()[&wheels::SLOTS[10]], 0xCB001234);
            });
        }
    }

    #[test]
    fn restoring_authoritative_custom_parts_never_substitutes_factory_colours() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            g.slots.borrow_mut().insert(wheels::RIMS, 0xB2A8A80F);
            g.slots.borrow_mut().insert(wheels::SURFACES[5], 0x87654321);
            g.slots.borrow_mut().insert(wheels::SLOTS[8], 0x87654322);
            let original = g.slots.borrow().clone();
            g.tick();
            drop_wheels(g);
            g.slots.borrow_mut().remove(&wheels::SURFACES[5]);
            g.tick();
            g.tick();
            assert_eq!(*g.slots.borrow(), original);
            assert!(!g
                .refills
                .borrow()
                .iter()
                .any(|entry| entry.1 == wheels::FULL_COLOUR));
        })
    }

    #[test]
    fn old_stock_car_with_missing_colour_channels_gets_one_repair() {
        run(|g| {
            factory(g);
            for &slot in &wheels::SLOTS[5..] {
                g.slots.borrow_mut().remove(&slot);
            }
            g.tick();
            assert!(g.refills.borrow().is_empty());
            g.tick();
            g.tick();
            check_factory(g);
            assert_eq!(g.refills.borrow().len(), 10);
            g.slots.borrow_mut().remove(&wheels::SLOTS[8]);
            for _ in 0..4 {
                g.tick();
            }
            assert_eq!(g.refills.borrow().len(), 10);
        });
    }

    #[test]
    fn untouched_or_different_registration_never_receives_previous_wheels() {
        run(|g| {
            factory(g);
            g.near = Some(true);
            for _ in 0..3 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
            g.decor.borrow_mut().insert(SERIAL, 235);
            drop_wheels(g);
            for _ in 0..4 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
        });
    }
    #[test]
    fn old_registration_workshop_drive_and_recall() {
        run(|g| {
            g.near = Some(true);
            let stock = g.slots.borrow().clone();
            let original = [55, 0, 0, 1, 32, 1, 0, policy::REGISTERED_PRESET];
            let mut row = original;
            assert!(!names::decorate_copy(&mut row));
            g.tick();
            assert!(names::current(CAR));
            assert_eq!(
                names::display(CAR, policy::MODEL_NAME),
                policy::VALIANT_LABEL
            );
            assert_eq!(
                names::display([6, 20], policy::MODEL_NAME),
                policy::MODEL_NAME
            );
            assert!(names::decorate_copy(&mut row));
            assert_eq!(
                row,
                [
                    55,
                    policy::VALIANT_LABEL,
                    0,
                    1,
                    32,
                    1,
                    0,
                    policy::REGISTERED_PRESET
                ]
            );
            assert_eq!(g.decor.borrow()[&FIRST], policy::VALIANT_LABEL);
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(*g.slots.borrow(), stock);
            assert_eq!(g.law.get(), 0xC4);
            assert_eq!(g.stars.get(), 2);
            assert_eq!(
                g.setters.borrow().as_slice(),
                [vehicle_api::INFLUENCE, vehicle_api::WANTED]
            );
            // Workshop script takes over. A purchase can replace the two
            // chosen slots and the monitor must never undo it.
            g.seated = false;
            g.tick();
            assert!(!names::current(CAR));
            assert_eq!(
                names::display(CAR, policy::MODEL_NAME),
                policy::VALIANT_LABEL
            );
            g.slots.borrow_mut().insert(MOD_SLOTS[0], 0xBB82D9DA);
            g.slots.borrow_mut().insert(MOD_SLOTS[2], 0x2FA4BF9E);
            g.tick();
            g.seated = true;
            g.near = Some(false);
            for _ in 0..15 {
                g.tick();
            }
            assert_eq!(g.switches.borrow().as_slice(), [(POLICE, CIVILIAN)]);
            assert_eq!(g.setters.borrow().len(), 2);
            assert_eq!(g.probes.get(), 2);
            assert!(g.refills.borrow().is_empty());
            assert_eq!(g.slots.borrow()[&MOD_SLOTS[0]], 0xBB82D9DA);
            assert_eq!(g.slots.borrow()[&MOD_SLOTS[2]], 0x2FA4BF9E);
            for slot in KEEP_SLOTS {
                assert_eq!(g.slots.borrow().get(&slot), stock.get(&slot));
            }
            // Game rebuilds the vehicle from its prior record.
            g.kit.set(POLICE);
            g.law.set(0x84);
            g.tick();
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(g.setters.borrow().last(), Some(&vehicle_api::INFLUENCE));
            assert_eq!(g.slots.borrow()[&MOD_SLOTS[2]], 0x2FA4BF9E);
            g.loaded = false;
            g.tick();
            assert_eq!(names::display(CAR, policy::MODEL_NAME), policy::MODEL_NAME);
            assert!(!names::decorate_copy(&mut original.clone()));
        })
    }

    #[test]
    fn delivery_guid_confirms_stale_theft_before_phone_opens() {
        run(|g| {
            g.law.set(0x88);
            g.synced = true;
            g.tick();
            assert_eq!(g.law.get(), 0xC4);
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(g.stars.get(), 2);
        })
    }

    #[test]
    fn unregistered_and_stolen_without_matching_inventory_are_untouched() {
        run(|g| {
            g.synced = false;
            g.decor.borrow_mut().remove(&SERIAL);
            g.law.set(0x88);
            g.tick();
            g.decor.borrow_mut().insert(SERIAL, 55);
            g.tick();
            let mut other = [4, 0, 0, 77, 32, 0, 0, 0];
            assert!(!names::decorate_copy(&mut other));
            g.tick();
            assert!(g.switches.borrow().is_empty());
            assert!(g.setters.borrow().is_empty());
            assert_eq!(g.decor.borrow()[&FIRST], 0);
            let mut current = [55, 0, 0, 77, 32, 0, 0, 0];
            names::decorate_copy(&mut current);
            g.tick();
            assert_eq!(g.law.get(), 0xC4);
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(g.setters.borrow().last(), Some(&SET_STOLEN));
            assert_eq!(g.stars.get(), 2);
        })
    }

    #[test]
    fn driver_only_exact_valiant_loading_and_script_guards() {
        run(|g| {
            // Valiant path only. The general rule for every registered police
            // vehicle has its own scenarios below.
            g.reaction = false;
            g.seated = false;
            g.tick();
            g.seated = true;
            g.driving = false;
            g.tick();
            g.driving = true;
            g.cutscene = true;
            g.tick();
            g.cutscene = false;
            g.model = 0x96F79E5E3405B7E9; // Coquette
            g.tag = false; // an ordinary car, even a registered one
            g.tick();
            g.tag = true;
            g.model = policy::TEMPESTA;
            g.slots.borrow_mut().remove(&KEEP_SLOTS[8]);
            g.tick();
            assert!(!names::current(CAR));
            assert_eq!(g.decor.borrow()[&FIRST], 0);
            g.slots
                .borrow_mut()
                .insert(KEEP_SLOTS[8], policy::POLICE_SOUND);
            g.script = false;
            g.tick();
            g.script = true;
            g.supported = false;
            for _ in 0..4 {
                g.tick();
            }
            assert!(g.switches.borrow().is_empty());
            assert!(g.setters.borrow().is_empty());
            g.supported = true;
            for _ in 0..4 {
                g.tick();
            }
            assert_eq!(g.kit.get(), CIVILIAN);
        })
    }

    #[test]
    fn unrelated_catalog_or_incomplete_equipment_refused() {
        run(|g| {
            g.variant = Some(0x170DEDA6);
            for _ in 0..4 {
                g.tick();
            }
            assert!(g.switches.borrow().is_empty());
            assert_eq!(g.law.get(), 0xC4);
        });
        run(|g| {
            g.slots.borrow_mut().remove(&KEEP_SLOTS[0]);
            g.slots.borrow_mut().insert(0x111, policy::VALIANT_PART);
            g.tick();
            assert!(g.switches.borrow().is_empty());
            g.slots
                .borrow_mut()
                .insert(KEEP_SLOTS[0], policy::VALIANT_TRIM[1]);
            g.tick();
            assert_eq!(g.kit.get(), CIVILIAN);
        })
    }

    #[test]
    fn whole_part_list_mismatch_restores_spec_once() {
        run(|g| {
            g.corrupt = true;
            for _ in 0..5 {
                g.tick();
            }
            assert_eq!(g.kit.get(), POLICE);
            assert_eq!(
                g.switches.borrow().as_slice(),
                [(POLICE, CIVILIAN), (CIVILIAN, POLICE)]
            );
        })
    }

    #[test]
    fn changed_handle_after_switch_prevents_stale_rollback() {
        run(|g| {
            g.disappear = true;
            g.tick();
            g.tick();
            assert_eq!(g.switches.borrow().as_slice(), [(POLICE, CIVILIAN)]);
        })
    }

    #[test]
    fn full_model_follows_the_active_game_translation_on_both_surfaces() {
        run(|g| {
            for full in [
                "Tempesta Valiant",
                "Valiant Tempesta",
                "Tempesta valente",
                "Tempesta Valiant",
            ] {
                *g.text.borrow_mut() = full.into();
                *g.alternate.borrow_mut() = Some(full.into());
                g.drive(4);
                let mut phone = [55, 0, 0, 7, 32, 1, 0, policy::MODIFIED_PRESET];
                assert!(names::decorate_copy(&mut phone));
                let model = names::display(CAR, policy::MODEL_NAME);
                assert_eq!(phone[1], model);
                assert_eq!(g.text(model).as_deref(), Some(full));
                assert_eq!(g.decor.borrow()[&FIRST], model);
                assert_eq!(g.text(policy::VALIANT_LABELS[1]).as_deref(), Some(full));
                assert_eq!(g.text(policy::MODEL_NAME).as_deref(), Some("Tempesta"));
                assert_eq!(names::display(CAR, 0x2045ABE8), 0x2045ABE8);
            }
            names::unload(g).unwrap();
            assert_eq!(
                g.text(policy::VALIANT_LABELS[1]).as_deref(),
                Some("Tempesta Valiant")
            );
        });
    }

    #[test]
    fn managed_copy_is_the_only_buffer_that_changes() {
        run(|g| {
            g.seated = false;
            g.tick();
            let mut source = [0xCEu8; 64];
            for (off, v) in [
                (0x14, 55),
                (0x18, policy::LEGACY_LABEL),
                (0x1C, 0),
                (0x30, policy::VALIANT_PRESET),
            ] {
                source[off..off + 4].copy_from_slice(&v.to_le_bytes());
            }
            let original = source;
            let mut copy = source;
            let mut ptr = copy.as_mut_ptr();
            unsafe {
                assert_eq!(names::finish_copy(source.as_ptr(), &mut ptr, 0), 0);
                assert_eq!(copy, original);
                assert_eq!(names::finish_copy(source.as_ptr(), &mut ptr, 1), 1);
                let mut same = source.as_mut_ptr();
                assert_eq!(names::finish_copy(source.as_ptr(), &mut same, 1), 1);
                let mut overlap = source.as_mut_ptr().add(1);
                assert_eq!(names::finish_copy(source.as_ptr(), &mut overlap, 1), 1);
                assert_eq!(
                    names::finish_copy(source.as_ptr(), std::ptr::null_mut(), 1),
                    1
                );
            }
            assert_eq!(source, original);
            let mut expected = source;
            expected[0x18..0x1C].copy_from_slice(&policy::VALIANT_LABEL.to_le_bytes());
            assert_eq!(copy, expected);
        });
    }

    #[test]
    fn phone_before_first_drive_and_old_save_repair() {
        run(|g| {
            *g.alternate.borrow_mut() = Some("Tempesta Valiant".into());
            g.seated = false;
            let stored = [55, 0, 0, 7, 32, 1, 0, policy::VALIANT_PRESET];
            let mut first = stored;
            assert!(!names::decorate_copy(&mut first));
            assert_eq!(first, stored);
            g.tick();
            assert!(names::decorate_copy(&mut first));
            assert_eq!(g.text(first[1]).as_deref(), Some("Tempesta Valiant"));
            assert_eq!(first[0], stored[0]);
            assert_eq!(first[2..], stored[2..]);
            assert_eq!(g.decor.borrow()[&FIRST], 0);
            let mut broken = [
                55,
                policy::LEGACY_LABEL,
                0,
                7,
                32,
                1,
                0,
                policy::MODIFIED_PRESET,
            ];
            assert!(names::decorate_copy(&mut broken));
            assert_eq!(broken[1], policy::VALIANT_LABEL);
            let mut other = [56, 0, 0, 7, 32, 1, 0, policy::MODIFIED_PRESET];
            assert!(!names::decorate_copy(&mut other));
            assert_eq!(other[1], 0);
            ENTRY.with(|v| v.set(Some(CAR)));
            let model = names::display(CAR, policy::MODEL_NAME);
            assert_eq!(model, first[1]);
            assert_eq!(
                format!("Pegassi {}", g.text(model).unwrap()),
                "Pegassi Tempesta Valiant"
            );
            assert_eq!(
                names::display([88, 8], policy::MODEL_NAME),
                policy::MODEL_NAME
            );
            g.seated = true;
            g.preset = policy::MODIFIED_PRESET;
            g.decor.borrow_mut().insert(FIRST, policy::LEGACY_LABEL);
            g.tick();
            assert_eq!(g.decor.borrow()[&FIRST], policy::VALIANT_LABEL);
            names::unload(g).unwrap();
            assert_eq!(g.text(model).as_deref(), Some("Tempesta Valiant"));
        });
    }

    #[test]
    fn missing_language_never_installs_a_blind_label() {
        run(|g| {
            g.seated = false;
            let mut row = [
                55,
                policy::LEGACY_LABEL,
                0,
                7,
                32,
                1,
                0,
                policy::VALIANT_PRESET,
            ];
            g.label = 0;
            g.tick();
            assert!(names::decorate_copy(&mut row));
            assert_eq!(row[1], 0);
            g.label = policy::VALIANT_LABEL;
            for placeholder in ["NULL", " null ", "", "   ", "~INVALID~"] {
                *g.text.borrow_mut() = placeholder.into();
                g.tick();
                assert!(!names::decorate_copy(&mut row));
                assert_eq!(row[1], 0);
                assert_eq!(names::display(CAR, policy::MODEL_NAME), policy::MODEL_NAME);
            }
            *g.text.borrow_mut() = "Tempesta Valiant".into();
            g.tick();
            assert!(names::decorate_copy(&mut row));
            assert_eq!(g.text(row[1]).as_deref(), Some("Tempesta Valiant"));
            g.seated = true;
            g.tick();
            assert_eq!(names::display(CAR, policy::MODEL_NAME), row[1]);
            assert_eq!(g.decor.borrow()[&FIRST], row[1]);
        });
    }

    #[test]
    fn recall_and_repeated_reload_use_full_model_with_old_variant_keys() {
        run(|g| {
            *g.alternate.borrow_mut() = Some("Valiant".into());
            g.preset = policy::MODIFIED_PRESET;
            for old in [
                policy::LEGACY_LABEL,
                policy::VALIANT_LABELS[1],
                policy::VALIANT_LABEL,
            ] {
                g.seated = false;
                g.loaded = false;
                g.tick();
                g.loaded = true;
                g.tick();
                let mut phone = [55, old, 0, 7, 32, 1, 0, policy::MODIFIED_PRESET];
                assert_eq!(
                    names::decorate_copy(&mut phone),
                    old != policy::VALIANT_LABEL
                );
                assert_eq!(g.text(phone[1]).as_deref(), Some("Tempesta Valiant"));
                let mut ordinary = [
                    56,
                    policy::MODEL_NAME,
                    0,
                    7,
                    32,
                    1,
                    0,
                    policy::MODIFIED_PRESET,
                ];
                assert!(!names::decorate_copy(&mut ordinary));
                assert_eq!(ordinary[1], policy::MODEL_NAME);
                g.decor.borrow_mut().insert(FIRST, old);
                g.seated = true;
                g.tick();
                assert_eq!(g.decor.borrow()[&FIRST], phone[1]);
                assert_eq!(names::display(CAR, policy::MODEL_NAME), phone[1]);
                assert_eq!(names::display(CAR, old), phone[1]);
                assert_eq!(names::display(CAR, 0x75C53988), 0x75C53988);
                assert_eq!(
                    g.text(policy::VALIANT_LABELS[1]).as_deref(),
                    Some("Valiant")
                );
            }
        });
    }

    #[test]
    fn localized_fallback_replaces_only_a_default() {
        run(|g| {
            g.label = policy::VALIANT_LABELS[2];
            g.decor.borrow_mut().insert(FIRST, policy::MODEL_NAME);
            g.tick();
            assert_eq!(g.decor.borrow()[&FIRST], g.label);
            assert_eq!(names::display(CAR, policy::MODEL_NAME), g.label);
            let mut row = [55, 0, 0, 1, 32, 1, 0, 0];
            assert!(names::decorate_copy(&mut row));
            assert_eq!(row[1], g.label);
        });
        run(|g| {
            g.decor.borrow_mut().insert(FIRST, 0x75C53988);
            g.decor.borrow_mut().insert(SECOND, 0x67B49D67);
            g.tick();
            assert_eq!(g.decor.borrow()[&FIRST], 0x75C53988);
            assert_eq!(g.decor.borrow()[&SECOND], 0x67B49D67);
            let mut row = [55, 0x75C53988, 0x67B49D67, 1, 32, 1, 0, 0];
            assert!(!names::decorate_copy(&mut row));
        })
    }

    #[test]
    fn defer_switch_until_part_queues_settle_without_delaying_law_fix() {
        run(|g| {
            g.pending = true;
            g.tick();
            assert!(g.switches.borrow().is_empty());
            assert_eq!(g.law.get(), 0xC4);
            g.pending = false;
            g.tick();
            assert_eq!(g.kit.get(), CIVILIAN);
            assert_eq!(g.probes.get(), 1);
        })
    }

    #[test]
    fn after_service_only_replace_empty_slots_after_two_stable_samples() {
        run(|g| {
            g.near = Some(true);
            g.tick();
            let original = g.slots.borrow().clone();
            for index in [0, 2, 4, 8, 10] {
                g.slots.borrow_mut().remove(&KEEP_SLOTS[index]);
            }
            g.slots.borrow_mut().insert(MOD_SLOTS[0], 0xBB82D9DA);
            g.slots.borrow_mut().insert(MOD_SLOTS[2], 0x2FA4BF9E);
            g.tick();
            g.tick();
            g.near = None;
            g.tick();
            g.near = Some(false);
            g.pending = true;
            g.tick();
            g.tick();
            g.pending = false;
            g.tick();
            assert!(g.refills.borrow().is_empty());
            g.tick();
            for _ in 0..5 {
                g.tick();
            }
            assert_eq!(g.refills.borrow().len(), 5);
            for slot in KEEP_SLOTS {
                assert_eq!(g.slots.borrow().get(&slot), original.get(&slot));
            }
            assert_eq!(g.slots.borrow()[&MOD_SLOTS[0]], 0xBB82D9DA);
            assert_eq!(g.slots.borrow()[&MOD_SLOTS[2]], 0x2FA4BF9E);
        })
    }

    #[test]
    fn body_subslots_and_performance_preserve_the_original_gear() {
        // A canard, hood, skirt, wing, etc. may never change the bumper
        // slot. Test each independently while keeping both tint and bumper
        // stock. Use an arbitrary extra slot for the subslot in this fixture.
        use valiant_rule::{fitted_options, TEMPESTA_OPTIONS};
        for (i, id) in TEMPESTA_OPTIONS.into_iter().enumerate() {
            assert_eq!(fitted_options(&[id]), 1u64 << i);
            assert_eq!(fitted_options(&[id, id, 0x12345678]), 1u64 << i);
        }
        let body = TEMPESTA_OPTIONS.into_iter().map(|id| (0x12345678, id));
        let performance = MOD_SLOTS[11..].iter().map(|&slot| (slot, 0xABCD0001));
        for (slot, id) in body.chain(performance) {
            run(|g| {
                g.near = Some(true);
                g.tick();
                let old = g.slots.borrow().clone();
                g.slots.borrow_mut().insert(slot, id);
                for i in [0, 2, 8] {
                    g.slots.borrow_mut().remove(&KEEP_SLOTS[i]);
                }
                g.tick();
                g.near = Some(false);
                g.tick();
                assert!(g.refills.borrow().is_empty());
                g.tick();
                g.tick();
                assert_eq!(g.refills.borrow().len(), 3);
                assert_eq!(g.slots.borrow()[&slot], id);
                for (key, value) in old {
                    assert_eq!(g.slots.borrow().get(&key), Some(&value));
                }
            });
        }
    }

    #[test]
    fn a_canceled_or_removed_upgrade_and_unrelated_parts_do_not_restore_gear() {
        for final_id in [0, 0x12345678, 0x93FAF852] {
            run(|g| {
                g.slots.borrow_mut().insert(0x111, 0x93FAF852);
                g.near = Some(true);
                g.tick();
                g.slots.borrow_mut().insert(0x111, 0xCC55E90B);
                g.tick();
                g.slots.borrow_mut().insert(0x111, final_id);
                g.slots.borrow_mut().remove(&KEEP_SLOTS[2]);
                g.near = Some(false);
                for _ in 0..5 {
                    g.tick();
                }
                assert!(g.refills.borrow().is_empty());
            });
        }
    }

    #[test]
    fn explicit_choices_and_untouched_shop_visits_never_trigger_recovery() {
        run(|g| {
            g.near = Some(true);
            g.slots.borrow_mut().insert(0x111, policy::VALIANT_PART);
            g.tick();
            g.near = Some(false);
            g.slots.borrow_mut().insert(MOD_SLOTS[0], 0x77524E5A);
            g.slots.borrow_mut().insert(KEEP_SLOTS[0], 0x11112222);
            g.slots.borrow_mut().remove(&KEEP_SLOTS[2]);
            g.slots.borrow_mut().insert(KEEP_SLOTS[3], 0x77777777);
            for _ in 0..4 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
            assert_eq!(g.slots.borrow()[&KEEP_SLOTS[0]], 0x11112222);
            assert_eq!(g.slots.borrow()[&KEEP_SLOTS[3]], 0x77777777);
        });
        run(|g| {
            g.near = Some(true);
            g.tick();
            g.near = Some(false);
            g.slots.borrow_mut().remove(&KEEP_SLOTS[10]);
            for _ in 0..4 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
        })
    }

    #[test]
    fn lost_slot_is_never_transferred_between_registrations() {
        run(|g| {
            g.near = Some(true);
            g.tick();
            g.near = Some(false);
            g.decor.borrow_mut().insert(SERIAL, 66);
            g.slots.borrow_mut().remove(&KEEP_SLOTS[10]);
            g.slots.borrow_mut().insert(MOD_SLOTS[0], 0x77524E5A);
            for _ in 0..5 {
                g.tick();
            }
            assert!(g.refills.borrow().is_empty());
        })
    }

    #[test]
    fn late_label_and_automatic_delivery_overwrite_rechecked() {
        run(|g| {
            g.label = 0;
            g.tick();
            assert_eq!(names::display(CAR, policy::MODEL_NAME), policy::MODEL_NAME);
            assert_eq!(g.decor.borrow()[&FIRST], 0);
            g.label = policy::VALIANT_LABEL;
            g.tick();
            g.tick();
            assert_eq!(names::display(CAR, 0), policy::VALIANT_LABEL);
            assert_eq!(g.decor.borrow()[&FIRST], policy::VALIANT_LABEL);
            g.decor.borrow_mut().insert(FIRST, 0);
            g.tick();
            g.tick();
            assert_eq!(g.decor.borrow()[&FIRST], policy::VALIANT_LABEL);
            g.decor.borrow_mut().insert(FIRST, 0x75C53988);
            for _ in 0..7 {
                g.tick();
            }
            assert_eq!(g.decor.borrow()[&FIRST], 0x75C53988);
        })
    }

    const OTHER: [u64; 2] = [7, 41];
    const PATROL: u64 = 0x1122334455667788;

    // An ordinary police vehicle, just taken: no serial and no stars.
    fn patrol(g: &mut Game) {
        g.model = PATROL;
        g.preset = 0;
        g.decor.borrow_mut().clear();
        g.slots.borrow_mut().clear();
        g.synced = false;
        g.law.set(0);
        g.lose_stars();
    }
    fn quiet(g: &Game) {
        assert!(g.crimes.borrow().is_empty(), "crime {:?}", g.crimes);
        assert_eq!((g.set_stars.get(), g.stars.get()), (0, 0));
    }
    fn reported(g: &Game, times: usize) {
        assert_eq!(g.crimes.borrow().len(), times, "{:?}", g.crimes);
        assert_eq!(g.set_stars.get(), 0);
    }

    #[test]
    fn freshly_stolen_valiant_is_never_taken_for_a_registered_one() {
        // The 0.14.0 session: serial present, not in the inventory, and the
        // stolen flag still clear on the first tick.
        run(|g| {
            g.preset = policy::VALIANT_PRESET;
            g.synced = false;
            g.law.set(0);
            g.lose_stars();
            g.advance(250);
            g.law.set(8);
            g.drive(60);
            assert!(g.setters.borrow().is_empty(), "exempted a stolen car");
            assert!(g.switches.borrow().is_empty());
            assert_eq!((g.kit.get(), g.law.get()), (POLICE, 8));
            assert_eq!(g.decor.borrow()[&FIRST], 0);
            reported(g, 1);
            assert_eq!(g.stars.get(), 2);
        })
    }

    #[test]
    fn every_unregistered_police_vehicle_brings_two_stars_once() {
        for model in [PATROL, policy::TEMPESTA, 0xB0A7, 0x4E11, 0xB1CE] {
            for law in [0, 8, 0x82] {
                run(|g| {
                    patrol(g);
                    g.model = model;
                    g.law.set(law);
                    g.drive(60);
                    assert_eq!(
                        *g.crimes.borrow(),
                        [(TWO_STARS as u16, theft_rule::SCRIPT_CRIME)]
                    );
                    assert_eq!(g.stars.get(), 2);
                    assert!(g.setters.borrow().is_empty());
                });
            }
        }
    }

    #[test]
    fn stars_can_be_lost_and_the_same_vehicle_never_repeats() {
        run(|g| {
            patrol(g);
            g.drive(20);
            reported(g, 1);
            g.lose_stars();
            g.drive(600);
            for _ in 0..3 {
                g.seated = false;
                g.drive(5);
                g.seated = true;
                g.drive(30);
            }
            g.loaded = false; // respawn
            g.drive(5);
            g.loaded = true;
            g.drive(60);
            reported(g, 1);
            assert_eq!(g.stars.get(), 0);
            // Another vehicle is another theft.
            HANDLE.with(|h| h.set(OTHER));
            g.drive(20);
            reported(g, 2);
            assert_eq!(g.stars.get(), 2);
            g.lose_stars();
            HANDLE.with(|h| h.set(CAR));
            g.drive(60);
            reported(g, 2);
        })
    }

    #[test]
    fn registered_vehicles_stay_quiet_and_are_exempt() {
        for model in [policy::TEMPESTA, PATROL, 0xB0A7] {
            run(|g| {
                g.model = model;
                g.law.set(8);
                g.lose_stars();
                g.drive(600);
                quiet(g);
                assert_eq!(g.law.get() & 0x4C, 0x44);
                // Flags are read every second and written only when needed.
                assert_eq!(g.setters.borrow().len(), 3);
                // Ordinary crimes are none of our business.
                g.stars.set(3);
                g.drive(30);
                assert_eq!(g.stars.get(), 3);
            });
        }
    }

    #[test]
    fn a_reloaded_registered_car_waits_for_the_inventory() {
        run(|g| {
            g.model = PATROL;
            g.lose_stars();
            g.law.set(0);
            g.inventory = false;
            g.drive(120);
            quiet(g);
            assert!(g.setters.borrow().is_empty());
            g.inventory = true;
            g.drive(60);
            quiet(g);
            assert_eq!(g.law.get() & 0x4C, 0x44);
        });
        // The list exists but this record arrives a little later.
        run(|g| {
            g.model = PATROL;
            g.lose_stars();
            g.synced = false;
            g.drive(9);
            g.synced = true;
            g.drive(60);
            quiet(g);
        });
    }

    #[test]
    fn a_serial_missing_from_a_loaded_inventory_is_a_theft() {
        run(|g| {
            patrol(g);
            g.decor.borrow_mut().insert(SERIAL, 99);
            g.inventory = false;
            g.drive(60);
            quiet(g);
            g.inventory = true;
            g.drive(2);
            quiet(g);
            g.drive(3);
            reported(g, 1);
        })
    }

    #[test]
    fn existing_stars_are_kept_and_only_topped_up() {
        for (before, score, crimes, after) in [(2, 180, 0, 2), (4, 1300, 0, 4), (1, 75, 1, 2)] {
            run(|g| {
                patrol(g);
                g.stars.set(before);
                g.score.set(score);
                g.drive(30);
                reported(g, crimes);
                assert_eq!(g.stars.get(), after);
                assert_eq!(g.score.get(), score.max(TWO_STARS));
                g.lose_stars();
                g.drive(60);
                reported(g, crimes);
            });
        }
    }

    #[test]
    fn missions_cutscenes_and_game_exemptions_are_left_alone() {
        run(|g| {
            patrol(g);
            g.mission = Some(true);
            g.drive(60);
            quiet(g);
            g.mission = Some(false); // still in the mission's vehicle
            g.drive(60);
            quiet(g);
        });
        run(|g| {
            patrol(g);
            g.cutscene = true;
            g.drive(10);
            g.cutscene = false;
            g.drive(60);
            quiet(g);
        });
        run(|g| {
            patrol(g);
            g.mission = None;
            g.drive(60);
            quiet(g);
        });
        for law in [4, 0x40] {
            run(|g| {
                patrol(g);
                g.law.set(law);
                g.drive(60);
                quiet(g);
                assert_eq!(g.law.get(), law);
            });
        }
    }

    #[test]
    fn only_a_seated_driver_of_a_police_vehicle_counts() {
        let cases: [fn(&mut Game); 7] = [
            |g| g.driving = false,
            |g| g.seated = false,
            |g| g.entering = true,
            |g| g.tag = false,
            |g| g.reaction = false,
            |g| g.supported = false,
            |g| g.script = false,
        ];
        for case in cases {
            run(|g| {
                patrol(g);
                case(g);
                g.drive(60);
                quiet(g);
                assert!(g.setters.borrow().is_empty());
            });
        }
        // Getting in and straight out again is not worth a chase.
        run(|g| {
            patrol(g);
            g.seated = false;
            g.drive(20);
            g.seated = true;
            g.drive(1);
            g.seated = false;
            g.drive(20);
            quiet(g);
        });
    }

    #[test]
    fn disabled_police_stay_disabled() {
        let cases: [fn(&mut Game); 3] =
            [|g| g.ignored = true, |g| g.wanted_off = true, |g| g.cap = 0];
        for case in cases {
            run(|g| {
                patrol(g);
                case(g);
                g.drive(60);
                quiet(g);
                (g.ignored, g.wanted_off, g.cap) = (false, false, 6);
                g.drive(60); // no late surprise for an old theft
                quiet(g);
            });
        }
    }

    #[test]
    fn a_refused_report_is_retried_once_with_the_engine_setter() {
        run(|g| {
            patrol(g);
            g.refuse_crimes = true;
            g.drive(60);
            assert_eq!(g.crimes.borrow().len(), 1);
            assert_eq!((g.set_stars.get(), g.stars.get()), (1, 2));
            g.lose_stars();
            g.drive(120);
            assert_eq!((g.set_stars.get(), g.stars.get()), (1, 0));
        });
        // Neither path works: give up quietly, no loop.
        run(|g| {
            patrol(g);
            (g.refuse_crimes, g.refuse_stars) = (true, true);
            g.drive(120);
            assert_eq!(g.crimes.borrow().len(), 1);
            assert_eq!((g.set_stars.get(), g.stars.get()), (1, 0));
        });
        // A mission started between the report and the check.
        run(|g| {
            patrol(g);
            g.refuse_crimes = true;
            while g.crimes.borrow().is_empty() {
                g.advance(250);
            }
            g.mission = Some(true);
            g.drive(60);
            assert_eq!((g.set_stars.get(), g.stars.get()), (0, 0));
        });
    }

    #[test]
    fn a_car_registered_while_driving_becomes_exempt_without_new_stars() {
        run(|g| {
            patrol(g);
            g.law.set(8);
            g.drive(20);
            reported(g, 1);
            g.lose_stars();
            g.near = Some(true);
            g.pay = true;
            g.drive(20);
            assert!(g.setters.borrow().is_empty());
            g.decor.borrow_mut().insert(SERIAL, 555);
            g.synced = true;
            g.drive(5);
            g.near = Some(false);
            g.drive(120);
            reported(g, 1);
            assert_eq!(g.stars.get(), 0);
            assert_eq!(g.law.get() & 0x4C, 0x44);
        })
    }

    #[test]
    fn a_vehicle_rebuilt_at_the_counter_waits_until_it_leaves() {
        run(|g| {
            patrol(g);
            g.near = Some(true);
            g.pay = true;
            g.drive(60);
            quiet(g);
            g.decor.borrow_mut().insert(SERIAL, 555);
            g.synced = true;
            g.near = Some(false);
            g.drive(60);
            quiet(g);
        });
        run(|g| {
            patrol(g);
            g.near = Some(true);
            g.drive(60);
            quiet(g);
            g.near = Some(false);
            g.drive(5);
            reported(g, 1);
        });
    }

    #[test]
    fn a_load_restarts_the_waiting_time() {
        run(|g| {
            g.loaded = false;
            patrol(g);
            g.drive(60);
            g.loaded = true;
            g.drive(9);
            quiet(g);
            g.drive(3);
            reported(g, 1);
        })
    }
}
