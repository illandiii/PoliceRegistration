//! Bring back the stock yield request for a driven, registered Valiant.
//! The base kit drops the police qualification at both siren input sites:
//! the lamps still work, but the car never enters the game's siren list.
//! The stock switch has no mission condition, so there is none here either.
//! The list is all that is touched: no kit, tag, law or vehicle flag.
use crate::{
    flag, item, names, policy,
    shop_filter::under_script_lock,
    tag_rule::CIVILIAN,
    traffic_api,
    valiant_rule::Owned,
    vehicle_api::{self, Vehicle},
    wheels, EQUIPMENT, SIREN,
};
use core::sync::atomic::{AtomicBool, Ordering};
use viper::{host::Mutex, Game, ScriptHandle};

/// Pause between two requests the game has not honoured.
const RETRY_MS: usize = 1000;

/// Why a registered car does not ask for right of way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    NoDriver,
    LightsOff,
    Unreadable,
    NotConfirmed,
    Kit(u32),
    Sound(u32),
    RoofBar(u32),
}

#[derive(Clone, Copy)]
struct Active {
    owner: Owned,
    id: u32,
    since: usize,
    added: bool,
    next: usize,
    last: Option<(bool, bool, bool)>,
}
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
static HELD: Mutex<Option<Held>> = Mutex::new(None);
static REPORTED: AtomicBool = AtomicBool::new(false);

fn finish(g: &Game, old: Active, why: Option<Held>, now: usize) {
    // No action on a despawned car, a reused handle or a different save.
    if vehicle_api::live_id(old.owner.car) != Some(old.id) || !names::same_serial(g, old.owner) {
        return;
    }
    // The light switch usually removed the entry already. A pending
    // request still needs its matching removal if the driver got out.
    if old.added {
        // SAFETY: same generation and serial, in the checked script lock.
        unsafe { traffic_api::queue(old.id, false) };
    }
    viper::log!(
        "PoliceRegistration: Valiant traffic end removed_request={} after={}ms because={:?}",
        old.added,
        now.saturating_sub(old.since),
        why
    );
}

fn candidate(g: &Game, owner: Option<Owned>) -> Result<(Owned, u32), Held> {
    let car = owner.ok_or(Held::NoDriver)?;
    let h = ScriptHandle(car.car);
    if !flag(g, h, SIREN).map_err(|_| Held::Unreadable)? {
        return Err(Held::LightsOff);
    }
    // SAFETY: supported() has checked all vehicle accessors. Resolve repeats
    // the driver, handle, model, inventory, serial and component checks.
    let v = unsafe { Vehicle::resolve(g, car) }.ok_or(Held::NotConfirmed)?;
    let kit = v.kit();
    if kit != CIVILIAN {
        return Err(Held::Kit(kit));
    }
    let sound = item(g, h, EQUIPMENT[3]).map_err(|_| Held::Unreadable)?;
    if sound != policy::POLICE_SOUND {
        return Err(Held::Sound(sound));
    }
    let bar = item(g, h, wheels::ROOFBAR).map_err(|_| Held::Unreadable)?;
    if bar != wheels::VALIANT_BAR {
        return Err(Held::RoofBar(bar));
    }
    if !v.still_live(car.car) {
        return Err(Held::NotConfirmed);
    }
    Ok((car, v.entity_id()))
}

/// One line for every change, so a silent refusal can't hide in the log.
fn explain(why: Option<Held>) {
    let before = core::mem::replace(&mut *HELD.lock(), why);
    if before == why {
        return;
    }
    if let Some(why) = why.filter(|w| !matches!(w, Held::NoDriver | Held::LightsOff)) {
        viper::log!(
            "PoliceRegistration: Valiant traffic lights on, not requested: {:?}",
            why
        );
    }
}

fn inspect(g: &Game, owner: Option<Owned>, now: usize) {
    let target = candidate(g, owner);
    let why = target.err();
    explain(why);
    let mut active = ACTIVE.lock().take();
    if let Some(old) = active {
        if Ok((old.owner, old.id)) != target {
            finish(g, old, why, now);
            active = None;
        }
    }
    let Ok((owner, id)) = target else { return };
    let mut state = active.unwrap_or(Active {
        owner,
        id,
        since: now,
        added: false,
        next: 0,
        last: None,
    });
    // SAFETY: a verified, currently driven car in the script lock.
    let (listed, filtered, road) = unsafe {
        (
            traffic_api::listed(id),
            traffic_api::filtered(id),
            traffic_api::on_road(id),
        )
    };
    if listed {
        // Honoured. If a new siren press drops the entry, ask at once.
        state.next = now;
    } else if now >= state.next {
        // SAFETY: this is the same entity as the membership query.
        unsafe { traffic_api::queue(id, true) };
        state.added = true;
        state.next = now.saturating_add(RETRY_MS);
    }
    let sample = (listed, filtered, road);
    if state.last != Some(sample) {
        viper::log!(
            "PoliceRegistration: Valiant traffic lights=on listed={} filtered={} on_road={} add_requested={} mission flag/script={:?}",
            listed, filtered, road, state.added, vehicle_api::mission_signs(g)
        );
        state.last = Some(sample);
    }
    *ACTIVE.lock() = Some(state);
}

pub fn monitor(g: &Game, owner: Option<Owned>, now: usize) {
    if owner.is_none() && ACTIVE.lock().is_none() {
        *HELD.lock() = None;
        return;
    }
    if traffic_api::supported(g) {
        REPORTED.store(false, Ordering::Relaxed);
        let _ = under_script_lock(g, || inspect(g, owner, now));
    } else if !REPORTED.swap(true, Ordering::Relaxed) {
        viper::log!("PoliceRegistration: traffic check unavailable on this build");
    }
}

pub fn reset(g: &Game) {
    monitor(g, None, 0);
    *ACTIVE.lock() = None;
    *HELD.lock() = None;
}
