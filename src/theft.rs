//! Taking a police vehicle that is not registered to the player brings the
//! police, once per vehicle. A registered one never does. All decisions are
//! in theft_rule.rs, this file only reads facts and carries them out.
use crate::{
    flag, names,
    registered::clear_interest,
    shop_filter::under_script_lock,
    theft_rule::{judge, points, Crime, Facts, Judged, Registry, Verdict, Why, READBACK, STARS},
    vehicle_api::{
        self, IN_VEHICLE, IS_POLICE, REPORT_CRIME, STAR_THRESHOLD, WANTED_OFF, WANTED_SCORE,
    },
    wheels::Area,
    STOLEN,
};
use viper::{__private::rt, commands::Args, host::Mutex, Error, Game, Result, ScriptHandle};

#[derive(Clone, Copy)]
struct Seat {
    car: [u64; 2],
    since: usize,
    missing: Option<usize>,
    said: Option<Why>,
}

#[derive(Clone, Copy)]
struct Check {
    at: usize,
    second: bool,
}

#[derive(Clone, Copy)]
struct State {
    player: Option<usize>,
    seat: Option<Seat>,
    judged: Judged,
    check: Option<Check>,
    owned: Option<([u64; 2], usize)>,
    told: bool,
}

const EMPTY: State = State {
    player: None,
    seat: None,
    judged: Judged::NEW,
    check: None,
    owned: None,
    told: false,
};
static STATE: Mutex<State> = Mutex::new(EMPTY);

pub fn reset() {
    *STATE.lock() = EMPTY;
}

fn ped_query(g: &Game, ped: ScriptHandle, cmd: u64) -> Option<u32> {
    let mut args = Args::new();
    args.handle(ped);
    // SAFETY: private callers use only (ped handle) -> int or BOOL queries.
    Some(unsafe { g.call_by_hash(cmd, &args, 1) }?.u32())
}

/// The police vehicle the player is really driving. Not while still getting
/// in, and not as a passenger.
fn driven(g: &Game) -> Result<Option<(ScriptHandle, u64)>> {
    let me = g.player()?;
    let Some(car) = me.vehicle()? else {
        return Ok(None);
    };
    let ped = me.entity().handle()?;
    let h = car.entity().handle()?;
    if h.0[0] == 0 || car.driver()?.and_then(|d| d.entity().handle().ok()) != Some(ped) {
        return Ok(None);
    }
    let mut args = Args::new();
    args.handle(ped).bool(false).bool(false).bool(false);
    // SAFETY: IS_PED_IN_ANY_VEHICLE(ped, BOOL, BOOL, BOOL) -> BOOL. With the
    // first flag set it would also be true while the ped is still entering.
    let seated = unsafe { g.call_by_hash(IN_VEHICLE, &args, 1) }
        .ok_or(Error::NotFound)?
        .bool();
    if !seated || !flag(g, h, IS_POLICE)? {
        return Ok(None);
    }
    Ok(Some((h, car.model()?.hash())))
}

fn police_off(g: &Game) -> Option<bool> {
    let me = g.player().ok()?;
    let ped = me.entity().handle().ok()?;
    Some(
        g.max_wanted_level() < STARS
            || me.ignored_by_police().ok()?
            || ped_query(g, ped, WANTED_OFF)? != 0,
    )
}

fn stars(g: &Game) -> Option<u32> {
    g.player().ok()?.wanted_level().ok()
}

/// The stock scripts' own way to give the player stars: a crime worth the
/// points still missing. It adds to the normal score and fades normally.
fn report(g: &Game) -> Option<u16> {
    let ped = g.player().ok()?.entity().handle().ok()?;
    under_script_lock(g, || {
        let mut level = Args::new();
        level.u32(STARS);
        // SAFETY: GET_WANTED_LEVEL_THRESHOLD(int) -> int.
        let threshold = unsafe { g.call_by_hash(STAR_THRESHOLD, &level, 1) }?.u32() as i32;
        let score = ped_query(g, ped, WANTED_SCORE)? as i32;
        let n = points(threshold, score)?;
        let crime = Crime::new(ped.0, n);
        let mut args = Args::new();
        args.ptr(crime.object());
        // SAFETY: REPORT_CRIME(object) -> void. It copies every field during
        // the call. Layout and alignment match build 1.0.2.1, see Crime.
        unsafe { g.call_by_hash(REPORT_CRIME, &args, 0) }?;
        Some(n)
    })
    .ok()
    .flatten()
}

fn readback(g: &Game, state: &mut State, now: usize) {
    let Some(check) = state.check.filter(|c| now >= c.at) else {
        return;
    };
    state.check = None;
    let level = stars(g);
    viper::log!(
        "PoliceRegistration: police reaction stars={:?} second attempt={}",
        level,
        check.second
    );
    // The report was refused. Use the engine's own setter, one time, and only
    // if nothing changed that would have prevented the report itself.
    if level == Some(0)
        && !check.second
        && vehicle_api::on_mission(g) == Some(false)
        && police_off(g) == Some(false)
    {
        let set = g.player().and_then(|me| me.set_wanted_level(STARS));
        viper::log!("PoliceRegistration: police reaction set stars={:?}", set);
        state.check = Some(Check {
            at: now + READBACK,
            second: true,
        });
    }
}

/// A registered police vehicle of any model gets the same three flags as the
/// registered Valiant, so officers ignore it.
fn exempt(g: &Game, state: &mut State, h: ScriptHandle, now: usize) {
    if state
        .owned
        .is_some_and(|(car, next)| car == h.0 && now < next)
    {
        return;
    }
    let first = !state.owned.is_some_and(|(car, _)| car == h.0);
    state.owned = Some((h.0, now + 1000));
    let changed = under_script_lock(g, || {
        let stolen = flag(g, h, STOLEN).ok()?;
        clear_interest(g, h, vehicle_api::law_bits_of(h.0)?, stolen)
    })
    .ok()
    .flatten();
    if first || changed != Some(false) {
        viper::log!(
            "PoliceRegistration: registered police vehicle, police interest cleared={:?}",
            changed
        );
    }
}

pub fn monitor(g: &Game) {
    let now = rt::sys::now_ms() as usize;
    if !viper::host::cheats_allowed() {
        return reset();
    }
    // Don't hold the lock while invoking a game command.
    let mut state = *STATE.lock();
    step(g, &mut state, now);
    *STATE.lock() = state;
}

fn step(g: &Game, state: &mut State, now: usize) {
    if g.player().is_err() {
        // Loading. Keep the judged vehicles: this also happens on respawn.
        state.player = None;
        state.seat = None;
        state.check = None;
        return;
    }
    let loaded = *state.player.get_or_insert(now);
    if !vehicle_api::reaction_supported(g) {
        if !core::mem::replace(&mut state.told, true) {
            viper::log!("PoliceRegistration: police reaction unavailable on this build");
        }
        return;
    }
    readback(g, state, now);
    let Some((h, model)) = driven(g).ok().flatten() else {
        state.seat = None;
        return;
    };
    let mut registry = names::registry(g, h);
    if registry == Registry::NotOwned && !vehicle_api::inventory_ready(g) {
        registry = Registry::Unknown;
    }
    if registry == Registry::Owned {
        exempt(g, state, h, now);
    }
    if state.judged.contains(h.0) {
        return;
    }
    let mut seat = state.seat.filter(|s| s.car == h.0).unwrap_or(Seat {
        car: h.0,
        since: now,
        missing: None,
        said: None,
    });
    if registry == Registry::NotOwned {
        seat.missing.get_or_insert(now);
    } else {
        seat.missing = None;
    }
    let law = under_script_lock(g, || vehicle_api::law_bits_of(h.0))
        .ok()
        .flatten();
    let mission = if g.cutscene_active() {
        Some(true)
    } else {
        vehicle_api::on_mission(g)
    };
    let facts = Facts {
        registry,
        mission,
        law,
        shop: vehicle_api::service_zone(g).map(|area| area != Area::Road),
        stars: stars(g),
        police_off: police_off(g),
        loaded_for: now.saturating_sub(loaded),
        seated_for: now.saturating_sub(seat.since),
        missing_for: seat.missing.map_or(0, |since| now.saturating_sub(since)),
    };
    let verdict = judge(&facts);
    let reason = match verdict {
        Verdict::Wait(why) => {
            if why != Why::Settling && seat.said != Some(why) {
                seat.said = Some(why);
                viper::log!(
                    "PoliceRegistration: police vehicle model={:016X} waiting: {:?}",
                    model,
                    why
                );
            }
            state.seat = Some(seat);
            return;
        }
        Verdict::Leave(why) => Some(why),
        Verdict::Report => None,
    };
    // Judged before the report: whatever its outcome, never twice.
    state.judged.add(h.0);
    state.seat = None;
    if let Some(why) = reason {
        viper::log!(
            "PoliceRegistration: police vehicle model={:016X} left alone: {:?} registry={:?} law={:02X?} stars={:?} mission flag/script={:?}",
            model, why, registry, law, facts.stars, vehicle_api::mission_signs(g)
        );
        return;
    }
    let sent = report(g);
    viper::log!(
        "PoliceRegistration: police vehicle model={:016X} taken, not registered ({:?}) law={:02X?} stars={:?} crime points={:?}",
        model, registry, law, facts.stars, sent
    );
    state.check = Some(Check {
        at: now + READBACK,
        second: false,
    });
}
