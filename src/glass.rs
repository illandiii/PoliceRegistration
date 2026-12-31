//! Window tint for a confirmed, driven Valiant on the civilian kit.
//! The police chassis keeps the siren mount, but omits five glass bindings.
//! Borrow them from the stock Tempesta ONLY in the material builder's scratch
//! list, after collection and before sorting. Never edit either part, the
//! catalogue, the installed item list, the selectors or the selected colours.
use crate::{
    shop_filter, tag_rule,
    vehicle_api::{pointer, read, signatures, word},
};
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use viper::{__private::rt::engine::plausible, hooks, host::Mutex, Game, Result};

const CALL: u32 = 0x0377A528;
const COLLECT: u32 = 0x0558DD90;
const CATALOG: usize = 0x0AB83EB8;
const DATABASE: usize = 0x0AB83EC0;
const MAP_VT: usize = 0x063E0E60;
const SELECTOR_VT: usize = 0x063E0EC0;
const POLICE_BODY: u32 = 0xA54C4888;
const STOCK_BODY: u32 = 0x5CB36189;
const CHASSIS: u32 = 0xD418625E;
const CAPACITY: usize = 256;
const LIST_BYTES: usize = 8 + CAPACITY * 8;

// Group, material priority, indices. The common layer covers all four panes.
// The stock selectors route one of the three colour channels to each pane.
const GLASS: [(u32, u32, &[u8]); 5] = [
    (0x84FC20A8, 1, &[0, 1, 2, 3]),
    (0x4A4780D9, 2, &[0]),
    (0x3156AA4F, 2, &[1]),
    (0xC181E2DC, 2, &[2]),
    (0xEA83BF97, 2, &[3]),
];
const SOURCES: [u32; 3] = [0xA1EEF4F7, 0xB43D1993, 0xB883221F];
const ALL: u32 = (1 << GLASS.len()) - 1;

// Build 1.0.2.1: stack arrays and argument forwarding, join keys, item
// traversal, descriptor types, catalogue layout, and material priority.
const CODE: &[(usize, &[u8])] = &[
    (0x0377A4F9, b"\x41\xbb\x00\x01\x00\x00\x48\x8d\x94\x24\x60\x03\x00\x00\x4c\x8d\x84\x24\x68\x0b\x00\x00\x4c\x89\x1a\x4d\x89\x18"),
    (0x0377A515, b"\x4c\x89\x54\x24\x38\xc5\xfa\x7f\x44\x24\x28\x4c\x89\x4c\x24\x20\x49\x89\xc1"),
    (0x0377A52D, b"\x48\x8d\x8c\x24\x68\x03\x00\x00\x44\x8b\x41\xfc"),
    (0x0377A598, b"\x41\x8b\x77\x14"),
    (0x0377A5C9, b"\x41\x8b\x4e\x10"),
    (0x0558DD90, b"\x41\x57\x41\x56\x41\x55\x41\x54\x56\x57\x55\x53\x48\x81\xec\x88\x00\x00\x00\x8b\x81\x04\x03\x00\x00"),
    (0x0558DE52, b"\x49\x8b\x8e\x08\x03\x00\x00\x48\x8b\x0c\xe9\x44\x8b\x79\x2c\x0f\xb6\x71\x70"),
    (0x0558DE85, b"\x48\x8b\x4f\x10\xba\x06\xe7\x38\x9f\x48\x8b\x01\xff\x10"),
    (0x0558DEAD, b"\x48\x8b\x4f\x10\xba\x02\x38\xb6\x5f\x48\x8b\x01\xff\x10"),
    (0x0558DED7, b"\x89\x11\x49\x89\x3c\xc4"),
    (0x03817BC6, b"\x4c\x8b\x0d\xeb\xc2\x36\x07"),
    (0x03817C39, b"\x4d\x8b\x49\x18\x4c\x8b\x15\x7c\xc2\x36\x07"),
    (0x03817C74, b"\x4d\x85\xdb\x74\x26\x41\x80\x7b\x19\x01\x75\x1f\x49\x8b\x43\x10"),
    (0x032E0D90, b"\x81\xfa\x06\xe7\x38\x9f"),
    (0x032E0C90, b"\x81\xfa\x02\x38\xb6\x5f"),
    (0x0377C670, b"\x8b\x71\x1c\x48\x85\xf6\x74\x7c\x8b\x41\x14\x4c\x8b\x79\x20"),
];

static BASE: AtomicUsize = AtomicUsize::new(0);
static INSTALLED: Mutex<Option<[u8; 5]>> = Mutex::new(None);
// One atomic snapshot of catalogue row and full ECS ID. No live object or
// descriptor address persists after its synchronous callback.
static TARGET: AtomicU64 = AtomicU64::new(0);
static LAST_STATE: AtomicU32 = AtomicU32::new(0);
static UPDATES: AtomicU32 = AtomicU32::new(0);
static ADDED: AtomicU32 = AtomicU32::new(0);
static SKIPS: AtomicU32 = AtomicU32::new(0);

fn object(address: usize) -> Option<usize> {
    pointer(address).filter(|p| plausible(*p))
}

struct Catalog {
    rows: usize,
    db: usize,
    count: u32,
    sorted: bool,
}

impl Catalog {
    fn open(base: usize) -> Option<Self> {
        let catalog = object(base + CATALOG)?;
        let count = word(catalog + 0x14)?;
        if !(1..=262_144).contains(&count) {
            return None;
        }
        let [ordered, dirty] = read::<2>(catalog + 0x20)?;
        Some(Self {
            rows: object(catalog + 0x18)?,
            db: object(base + DATABASE)?,
            count,
            sorted: ordered == 1 && dirty != 1,
        })
    }

    fn item(&self, row: u32) -> Option<usize> {
        if row >= self.count {
            return None;
        }
        let offset = word(self.rows + row as usize * 4)?;
        let p = self.db + offset as usize;
        (offset != 0 && plausible(p)).then_some(p)
    }

    // Mirror GET_VEHICLE_MOD_ITEM_SLOT's ordered / unordered lookup once
    // under the script lock. Never scan the catalogue in the renderer.
    fn stock_row(&self) -> Option<u32> {
        if !self.sorted {
            return (0..self.count)
                .find(|&i| self.item(i).and_then(|p| word(p + 0x20)) == Some(STOCK_BODY));
        }
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match word(self.item(mid)? + 0x20)?.cmp(&STOCK_BODY) {
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
                core::cmp::Ordering::Equal => return Some(mid),
            }
        }
        None
    }

    fn bindings(&self, base: usize, row: u32) -> Option<[usize; 5]> {
        let body = self.item(row)?;
        if word(body + 0x20)? != STOCK_BODY
            || read::<1>(body + 0x19)?[0] != 1
            || word(object(body + 0x10)? + 0x0c)? != CHASSIS
        {
            return None;
        }
        let first = read::<1>(body + 0x70)?[0] as usize;
        let end = word(body + 0x2c)? as usize;
        if end > 256 || first + GLASS.len() > end {
            return None;
        }
        let traits = object(body + 0x30)?;
        let mut found = [0; 5];
        for i in first..end {
            let descriptor = object(object(traits + i * 8)? + 0x10)?;
            if pointer(descriptor)? != base + MAP_VT {
                continue;
            }
            let group = word(descriptor + 0x10)?;
            if let Some(j) = group_index(group) {
                if found[j] != 0 || !valid_binding(descriptor, j) {
                    return None;
                }
                found[j] = descriptor;
            }
        }
        (!found.contains(&0)).then_some(found)
    }
}

fn group_index(group: u32) -> Option<usize> {
    GLASS.iter().position(|&(key, _, _)| key == group)
}

fn valid_binding(p: usize, index: usize) -> bool {
    let (_, priority, panes) = GLASS[index];
    if word(p + 0x14) != Some(priority) || word(p + 0x1c) != Some(panes.len() as u32) {
        return false;
    }
    // A one-byte index can be unaligned and at the end of a page.
    let Some(indices) = pointer(p + 0x20).filter(|p| (0x10000..0x7fff_ffff_0000).contains(p))
    else {
        return false;
    };
    panes
        .iter()
        .enumerate()
        .all(|(i, &v)| read::<1>(indices + i) == Some([v]))
}

// The car can change while the workshop is assembling a preview. Check
// the live component again, including its sole chassis, on every rebuild.
fn police_chassis(component: usize) -> Option<bool> {
    if word(component + 0x2e0)? != tag_rule::CIVILIAN {
        return Some(false);
    }
    let count = word(component + 0x304)? as usize;
    if !(1..=512).contains(&count) {
        return None;
    }
    let items = object(component + 0x308)?;
    let mut found = false;
    for i in 0..count {
        let item = object(items + i * 8)?;
        if word(object(item + 0x10)? + 0xc)? == CHASSIS {
            if found || word(item + 0x20)? != POLICE_BODY {
                return Some(false);
            }
            found = true;
        }
    }
    Some(found)
}

fn list_length(list: usize) -> Option<usize> {
    if word(list)? as usize != CAPACITY {
        return None;
    }
    let n = word(list + 4)? as usize;
    (n <= CAPACITY).then_some(n)
}

// Do not interfere with an incomplete preview or mix in custom selectors.
// Only inspect initialized entries. Existing valid bindings always win.
fn groups(base: usize, list: usize, n: usize, selectors: bool) -> Option<u32> {
    let mut mask = 0;
    for i in 0..n {
        let p = object(list + 8 + 8 * i)?;
        let key = word(p + if selectors { 0x14 } else { 0x10 })?;
        let Some(j) = group_index(key) else { continue };
        if mask & (1 << j) != 0 {
            return None;
        }
        if selectors {
            let channel = word(p + 0x10)?;
            if pointer(p)? != base + SELECTOR_VT
                || read::<1>(p + 0x22)?[0] & 0x20 == 0
                || !SOURCES.contains(&channel)
                || (j == 0 && channel != SOURCES[0])
            {
                return None;
            }
        } else if pointer(p)? != base + MAP_VT || !valid_binding(p, j) {
            return None;
        }
        mask |= 1 << j;
    }
    Some(mask)
}

const BODY_CHANGED: u32 = 1;
const LIST_INVALID: u32 = 2;
const SELECTORS_MISSING: u32 = 4;
const MAP_CONFLICT: u32 = 8;
const NO_SPACE: u32 = 16;
const DONOR_INVALID: u32 = 32;

// SAFETY: only called on the verified builder's two writable, consecutive
// private stack arrays after the original collector has returned.
unsafe fn complete(
    base: usize,
    target: u64,
    component: usize,
    maps: usize,
    selectors: usize,
) -> core::result::Result<u32, u32> {
    if police_chassis(component) != Some(true) {
        return Err(BODY_CHANGED);
    }
    if !plausible(maps) || selectors != maps + LIST_BYTES {
        return Err(LIST_INVALID);
    }
    let count = list_length(maps).ok_or(LIST_INVALID)?;
    let n = list_length(selectors).ok_or(LIST_INVALID)?;
    if groups(base, selectors, n, true) != Some(ALL) {
        return Err(SELECTORS_MISSING);
    }
    let have = groups(base, maps, count, false).ok_or(MAP_CONFLICT)?;
    if have == ALL {
        return Ok(0);
    }
    let missing = (ALL ^ have).count_ones();
    if count + missing as usize > CAPACITY {
        return Err(NO_SPACE);
    }
    let bindings = Catalog::open(base)
        .and_then(|cat| cat.bindings(base, (target >> 32) as u32))
        .ok_or(DONOR_INVALID)?;
    if target != TARGET.load(Ordering::Acquire) {
        return Err(BODY_CHANGED);
    }
    // All checks have passed. Only the unused tail and then count change.
    let mut end = count;
    for (i, p) in bindings.into_iter().enumerate() {
        if have & (1 << i) == 0 {
            unsafe { ((maps + 8 + 8 * end) as *mut usize).write(p) };
            end += 1;
        }
    }
    unsafe { ((maps + 4) as *mut u32).write(end as u32) };
    Ok(missing)
}

type Collector = unsafe extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize);

unsafe extern "C" fn collect(
    component: usize,
    maps: usize,
    selectors: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
) {
    let base = BASE.load(Ordering::Acquire);
    // SAFETY: one verified x64 call. Forward all eight arguments including
    // the five other material lists. The caller ignores the return register.
    let original: Collector = unsafe { core::mem::transmute(base + COLLECT as usize) };
    unsafe { original(component, maps, selectors, a, b, c, d, e) };
    let target = TARGET.load(Ordering::Acquire);
    if target == 0 || !plausible(component) {
        return;
    }
    let Some(owner) = pointer(component + 8)
        .map(|p| p & !15)
        .filter(|p| plausible(*p))
    else {
        return;
    };
    if word(owner + 0x9c) != Some(target as u32) {
        return;
    }
    match unsafe { complete(base, target, component, maps, selectors) } {
        Ok(n) => {
            ADDED.fetch_add(n, Ordering::Relaxed);
            UPDATES.fetch_add(1, Ordering::Relaxed);
        }
        Err(reason) => {
            SKIPS.fetch_or(reason, Ordering::Relaxed);
        }
    }
}

fn site() -> [hooks::CallSite; 1] {
    [hooks::CallSite {
        call_rva: CALL,
        original_rva: COLLECT,
        replacement: collect as *const _,
    }]
}

fn install(base: usize) -> bool {
    let mut installed = INSTALLED.lock();
    if let Some(saved) = *installed {
        return read(base + CALL as usize) == Some(saved);
    }
    BASE.store(base, Ordering::Release);
    // SAFETY: watch() runs under the script lock for a verified game.
    // VIper checks the original branch and retains callback images on reload.
    if !matches!(
        unsafe { hooks::redirect_with_tail_jumps(base, hooks::game_size(), &site(), &[]) },
        Ok(hooks::HookStatus::Installed)
    ) {
        return false;
    }
    *installed = read(base + CALL as usize);
    installed.is_some()
}

fn diagnostics() {
    let updates = UPDATES.swap(0, Ordering::Relaxed);
    let added = ADDED.swap(0, Ordering::Relaxed);
    let skips = SKIPS.swap(0, Ordering::Relaxed);
    if updates != 0 || skips != 0 || added != 0 {
        viper::log!(
            "PoliceRegistration: glass complete={} links_added={} skip_mask={:02X}",
            updates,
            added,
            skips
        );
    }
}

fn unavailable(state: u32, why: &str) -> bool {
    TARGET.store(0, Ordering::Release);
    if LAST_STATE.swap(state, Ordering::Relaxed) != state {
        viper::log!("PoliceRegistration: glass inactive ({})", why);
    }
    false
}

// Called in the same script lock as Vehicle::resolve after checking the
// driver, entity, serial, equipment, ownership and successful kit selection.
// Return true only on activation. A delivered car may already have built
// its initial materials before the driver and serial were confirmed.
pub fn watch(id: u32, parts: &[u32]) -> bool {
    diagnostics();
    if id & 0x003E0000 != 0x00040000 || !parts.contains(&POLICE_BODY) || parts.contains(&STOCK_BODY)
    {
        return unavailable(1, "police chassis absent or ambiguous");
    }
    let old = TARGET.load(Ordering::Acquire);
    if old as u32 == id {
        return false;
    }
    TARGET.store(0, Ordering::Release);
    let base = hooks::game_base();
    if base == 0
        || hooks::game_size() != 0x0B06D000
        || !signatures(base, CODE)
        || pointer(base + MAP_VT) != Some(base + 0x032E0D90)
        || pointer(base + SELECTOR_VT) != Some(base + 0x032E0C90)
    {
        return unavailable(2, "material code changed");
    }
    let Some((row, catalog)) = Catalog::open(base).and_then(|cat| Some((cat.stock_row()?, cat)))
    else {
        return unavailable(3, "stock chassis not found");
    };
    if catalog.bindings(base, row).is_none() {
        return unavailable(4, "stock bindings differ");
    }
    if !install(base) {
        return unavailable(5, "material collector unavailable");
    }
    LAST_STATE.store(0, Ordering::Relaxed);
    TARGET.store((u64::from(row) << 32) | u64::from(id), Ordering::Release);
    viper::log!("PoliceRegistration: glass active (Valiant chassis, 5 stock links verified)");
    true
}

pub fn clear() {
    if TARGET.swap(0, Ordering::AcqRel) != 0 {
        diagnostics();
    }
    LAST_STATE.store(0, Ordering::Relaxed);
}

pub fn unload(g: &Game) -> Result<()> {
    clear();
    let mut installed = INSTALLED.lock();
    let Some(ours) = *installed else {
        return Ok(());
    };
    let base = hooks::game_base();
    if base != 0
        && shop_filter::under_script_lock(g, || {
            // SAFETY: restore only our own saved branch on the same build.
            read(base + CALL as usize) == Some(ours)
                && matches!(
                    unsafe { hooks::restore_branch_sites(base, hooks::game_size(), &site(), &[]) },
                    Ok(1)
                )
        })?
    {
        *installed = None;
    }
    Ok(())
}
