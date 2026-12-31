//! Registered Valiants only. Use the same stock kit selector as the vehicle
//! builder, without calling the preset routine that replaces equipped parts.
use crate::{
    flag, glass, item, policy, shop, shop_filter,
    tag_rule::{CIVILIAN, POLICE, TEMPESTA_ITEM},
    valiant_rule::{
        fitted_options, Appearance, LawChanges, Owned, Visit, FRONT_CANARDS, FRONT_SPLITTERS,
        FRONT_TINTS, KEEP_SLOTS, MOD_SLOTS,
    },
    vehicle_api::{self, Vehicle, INFLUENCE, IS_POLICE, WANTED},
    wheels::{self, Area, Guard, Reading, Repair},
    SET_STOLEN, STOLEN,
};
use viper::{commands::Args, host::Mutex, Game, ScriptHandle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spec {
    Base,
    Changed,
    AwaitingParts,
    AwaitingCatalog,
    Other,
    Declined,
    Restored,
    CheckRequired,
    Blocked,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Report {
    spec: Spec,
    kit: u32,
    total: usize,
    appearance: Appearance,
    examples: [u32; 3],
    requested: [u32; KEEP_SLOTS.len()],
    police: bool,
    law: Option<u8>,
    law_ok: bool,
    stolen: bool,
    region: Option<Area>,
    wheel_read: Option<Reading>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Failure {
    Script,
    Build,
    Identity,
    Equipment,
    Slots,
    PartList,
    Class,
    Stolen,
    Readback,
}

#[derive(Clone, Copy)]
struct State {
    owner: Option<Owned>,
    previous: Option<Report>,
    visit: Option<Visit>,
    driving: bool,
    next: usize,
    blocked: bool,
    error: Option<Failure>,
    wheels: Guard,
}

const EMPTY: State = State {
    owner: None,
    previous: None,
    visit: None,
    driving: false,
    next: 0,
    blocked: false,
    error: None,
    wheels: Guard::NEW,
};

static STATE: Mutex<State> = Mutex::new(EMPTY);

#[derive(Clone, Copy)]
struct Approach {
    driver_car: Owned,
    guard: Guard,
    expires: usize,
}

static APPROACH: Mutex<Option<Approach>> = Mutex::new(None);

pub fn reset() {
    glass::clear();
    *STATE.lock() = EMPTY;
    *APPROACH.lock() = None;
}

// A temporarily empty trim slot must not make us forget the very vehicle
// we just watched enter Euroform. Both the script handle and serial have
// to match the car whose complete signature was captured on approach.
pub fn returning_from_shop(owned: Owned) -> bool {
    let state = STATE.lock();
    state.owner == Some(owned) && (state.visit.is_some() || state.wheels.inside())
}

fn slots<const N: usize>(g: &Game, h: ScriptHandle, keys: [u32; N]) -> Option<[u32; N]> {
    let mut values = [0; N];
    for (out, key) in values.iter_mut().zip(keys) {
        *out = item(g, h, key).ok()?;
    }
    Some(values)
}

// Pay 'n' Spray may rebuild a car before it receives a serial. Remember
// its wheels on approach. No modification is allowed until registration
// is confirmed, and only the same 128-bit vehicle handle can inherit it.
pub fn remember_approach(g: &Game, car: Owned, now: usize) {
    if APPROACH
        .lock()
        .is_some_and(|s| s.driver_car == car && now < s.expires)
    {
        return;
    }
    if !vehicle_api::supported(g) || vehicle_api::service_zone(g) != Some(Area::Pay) {
        return;
    }
    let h = ScriptHandle(car.car);
    let Some(reading) = shop_filter::under_script_lock(g, || {
        let wheels = slots(g, h, wheels::SLOTS)?;
        let layout = item(g, h, KEEP_SLOTS[3]).ok()?;
        (wheels[0] != 0 && wheels[0] != u32::MAX).then_some(Reading {
            wheels,
            layout,
            face: slots(g, h, wheels::SURFACES)?,
            extra: item(g, h, wheels::EXTRA_SURFACE).ok()?,
            total: 0,
        })
    })
    .ok()
    .flatten() else {
        return;
    };
    *APPROACH.lock() = Some(Approach {
        driver_car: car,
        guard: Guard::from_approach(reading, Area::Pay),
        expires: now.saturating_add(180_000),
    });
    viper::log!(
        "PoliceRegistration: pre-registration rim={:08X} captured at Pay n Spray",
        reading.wheels[0]
    );
}

fn appearance(g: &Game, h: ScriptHandle, parts: &[u32]) -> Option<Appearance> {
    Some(Appearance {
        keep: slots(g, h, KEEP_SLOTS)?,
        mods: slots(g, h, MOD_SLOTS)?,
        options: fitted_options(parts),
    })
}

fn police_check(g: &Game, vehicle: &Vehicle, h: ScriptHandle, stolen: bool) -> Option<u8> {
    clear_interest(g, h, vehicle.law_bits()?, stolen)?;
    vehicle.law_bits()
}

/// Registered vehicles only, in the script lock. Says whether any of the
/// three flags had to change.
pub(crate) fn clear_interest(g: &Game, h: ScriptHandle, law: u8, stolen: bool) -> Option<bool> {
    let change = LawChanges::needed(law, stolen);
    let mut args = Args::new();
    args.handle(h).bool(false);
    for (cmd, needed) in [
        (INFLUENCE, change.influence),
        (WANTED, change.wanted),
        (SET_STOLEN, change.stolen),
    ] {
        if needed {
            // SAFETY: all three handlers take (vehicle handle, bool) -> void.
            // There are no calls on the player, dispatch, or wanted level.
            unsafe { g.call_by_hash(cmd, &args, 0) }?;
        }
    }
    Some(change.any())
}

struct Before<'a> {
    look: Appearance,
    presets: [u32; 2],
    police: bool,
    parts: &'a [u32],
}

fn switch_spec(g: &Game, v: &Vehicle, h: ScriptHandle, old: Before<'_>) -> Spec {
    let kit = v.kit();
    if kit == CIVILIAN {
        return Spec::Base;
    }
    if kit != POLICE {
        return Spec::Other;
    }
    let mapped = shop::variant(g, CIVILIAN);
    if matches!(mapped, None | Some(0)) {
        return Spec::AwaitingCatalog;
    }
    if mapped != Some(TEMPESTA_ITEM) || shop::fitted(g, h) != Some(kit) {
        return Spec::Declined;
    }
    if !v.settled() || !old.look.can_switch(kit, mapped, old.parts) || !v.still_live(h.0) {
        return Spec::AwaitingParts;
    }
    // SAFETY: the owner, model, component, registration, kit, shop item and
    // fitted parts were verified in this same synchronous script context.
    if !unsafe { v.switch(POLICE, CIVILIAN) } {
        return Spec::Declined;
    }
    if !v.still_live(h.0) {
        return Spec::CheckRequired;
    }
    if v.kit() == POLICE {
        return Spec::Declined;
    }
    if v.kit() == CIVILIAN
        && shop::fitted(g, h) == Some(CIVILIAN)
        && v.presets() == Some(old.presets)
        && v.parts().as_deref() == Some(old.parts)
        && appearance(g, h, old.parts) == Some(old.look)
        && flag(g, h, IS_POLICE).ok() == Some(old.police)
    {
        return Spec::Changed;
    }
    // Never rebuild a car or overwrite a purchase. On an immediate mismatch
    // revert only our kit selection and stop attempts on this vehicle.
    if v.still_live(h.0)
        && unsafe { v.switch(CIVILIAN, POLICE) }
        && v.still_live(h.0)
        && v.kit() == POLICE
        && v.presets() == Some(old.presets)
        && v.parts().as_deref() == Some(old.parts)
        && appearance(g, h, old.parts) == Some(old.look)
        && flag(g, h, IS_POLICE).ok() == Some(old.police)
    {
        Spec::Restored
    } else {
        Spec::CheckRequired
    }
}

fn wheel_read(g: &Game, h: ScriptHandle, look: Appearance, parts: &[u32]) -> Option<Reading> {
    let mut values = wheels::EMPTY;
    for (i, slot) in wheels::SLOTS.into_iter().enumerate() {
        let value = match slot {
            wheels::RIMS => look.keep[2],
            wheels::TYRES => look.keep[4],
            _ => item(g, h, slot).ok()?,
        };
        if value == u32::MAX || (value != 0 && !parts.contains(&value)) {
            return None;
        }
        values[i] = value;
    }
    let face = slots(g, h, wheels::SURFACES)?;
    let extra = item(g, h, wheels::EXTRA_SURFACE).ok()?;
    if face
        .into_iter()
        .chain([extra])
        .any(|id| id != 0 && !parts.contains(&id))
    {
        return None;
    }
    Some(Reading {
        wheels: values,
        layout: look.keep[3],
        face,
        extra,
        total: parts.len(),
    })
}

fn service_wheels(
    g: &Game,
    v: &Vehicle,
    h: ScriptHandle,
    guard: &mut Guard,
    area: Option<Area>,
    look: Appearance,
    parts: &[u32],
) -> Option<Reading> {
    let Some(now) = wheel_read(g, h, look, parts) else {
        guard.interrupt();
        return None;
    };
    let settled = v.settled();
    if settled && guard.queued != Repair::default() {
        let mut missed = wheels::EMPTY;
        for (i, requested) in guard.queued.items.iter().copied().enumerate() {
            if requested != 0 && (now.wheels[i] != requested || !parts.contains(&requested)) {
                missed[i] = requested;
            }
        }
        let surface_ok = guard
            .queued
            .surface
            .into_iter()
            .zip(now.face)
            .all(|(want, have)| want == 0 || want == have);
        viper::log!(
            "PoliceRegistration: rim recovery readback={} missing={:08X?} surface_ok={}",
            missed == wheels::EMPTY && surface_ok,
            missed,
            surface_ok
        );
        guard.queued = Repair::default();
    }
    let baseline = look.signature()
        && look.keep[10] == wheels::VALIANT_BAR
        && parts.contains(&policy::VALIANT_PART);
    let plan = guard.sample(area, settled, look.signature(), baseline, now);
    if plan != Repair::default() {
        for (i, id) in plan.items.into_iter().enumerate() {
            if id == 0 || parts.contains(&id) || now.wheels[i] != 0 {
                continue;
            }
            if v.refill(g, h, wheels::SLOTS[i], id) {
                guard.queued.items[i] = id;
            }
        }
        let style_ok = now.wheels[0] != 0 || guard.queued.items[0] != 0;
        if style_ok && now.layout == 0 && now.extra == 0 {
            if plan.full_colour
                && now.face == wheels::BARE
                && !wheels::COLOURED.iter().any(|id| parts.contains(id))
            {
                if v.refill(g, h, wheels::LAYOUT, wheels::FULL_COLOUR) {
                    guard.queued.full_colour = true;
                    guard.queued.surface = wheels::COLOURED;
                }
            } else {
                for (i, id) in plan.surface.into_iter().enumerate() {
                    if id != 0
                        && now.face[i] == 0
                        && !parts.contains(&id)
                        && v.refill(g, h, wheels::SURFACES[i], id)
                    {
                        guard.queued.surface[i] = id;
                    }
                }
            }
        }
        viper::log!(
            "PoliceRegistration: rim recovery zone={:?} plan={:08X?} queued={:08X?}",
            area,
            plan,
            guard.queued
        );
    }
    Some(now)
}

fn inspect(
    g: &Game,
    owned: Owned,
    state: State,
    entering: bool,
) -> Result<(Report, Option<Visit>, Guard), Failure> {
    // SAFETY: monitor checked vehicle_api::supported before acquiring the
    // script lock. No engine address escapes this call.
    let v = unsafe { Vehicle::resolve(g, owned) }.ok_or(Failure::Identity)?;
    let h = ScriptHandle(owned.car);
    let parts = v.parts().ok_or(Failure::PartList)?;
    let look = appearance(g, h, &parts).ok_or(Failure::Slots)?;
    let presets = v.presets().ok_or(Failure::Identity)?;
    if !look.signature()
        && !parts.contains(&policy::VALIANT_PART)
        && !presets.contains(&policy::VALIANT_PRESET)
        && state.visit.is_none()
        && !state.wheels.inside()
    {
        return Err(Failure::Equipment);
    }
    let police = flag(g, h, IS_POLICE).map_err(|_| Failure::Class)?;
    let stolen = flag(g, h, STOLEN).map_err(|_| Failure::Stolen)?;
    let response = police_check(g, &v, h, stolen);
    let before = Before {
        look,
        presets,
        police,
        parts: &parts,
    };
    let spec = if state.blocked {
        Spec::Blocked
    } else {
        switch_spec(g, &v, h, before)
    };
    if spec == Spec::CheckRequired || !v.still_live(owned.car) {
        return Err(Failure::Readback);
    }
    if spec == Spec::Changed || (spec == Spec::Base && entering) {
        v.catalog(g);
    }
    let examples = [FRONT_CANARDS, FRONT_SPLITTERS, FRONT_TINTS].map(|group| {
        group
            .into_iter()
            .find(|id| parts.contains(id))
            .unwrap_or_default()
    });
    let law = v.law_bits();
    let stolen = flag(g, h, STOLEN).map_err(|_| Failure::Stolen)?;
    let mut visit = state.visit;
    let mut requested = [0; KEEP_SLOTS.len()];
    let kit = v.kit();
    let mut guard = state.wheels;
    let region = vehicle_api::service_zone(g);
    let mut wheel_read = None;
    if matches!(spec, Spec::Changed | Spec::Base) {
        let settled = v.settled();
        if glass::watch(v.entity_id(), &parts)
            && settled
            // Four glass selectors and three colour channels. The two
            // enclosing purchase recipes are never required as fitted parts.
            && look.mods[2..6].iter().chain(&look.mods[7..10])
                .all(|id| *id != 0 && parts.contains(id))
        {
            v.request_materials(owned.car);
        }
        wheel_read = service_wheels(g, &v, h, &mut guard, region, look, &parts);
        let near = region.map(|area| area != Area::Road);
        let missing = Visit::sample(&mut visit, near, settled, look);
        for (i, lost) in missing.into_iter().enumerate() {
            if lost == 0 || parts.contains(&lost) || guard.queued.items.contains(&lost) {
                continue;
            }
            if i == 3
                && wheel_read.is_none_or(|r| {
                    r.face != wheels::BARE || r.extra != 0 || guard.queued.surface != wheels::BARE
                })
            {
                continue;
            }
            if v.refill(g, h, KEEP_SLOTS[i], lost) {
                requested[i] = lost;
            }
            viper::log!(
                "PoliceRegistration: after Euroform empty slot={:08X} original part={:08X} queued={}",
                KEEP_SLOTS[i], lost, requested[i] != 0
            );
        }
    } else {
        glass::clear();
        visit = None;
        guard.interrupt();
    }
    Ok((
        Report {
            spec,
            kit,
            total: parts.len(),
            appearance: look,
            examples,
            requested,
            police,
            law,
            law_ok: response.is_some()
                && law.is_some_and(|bits| !LawChanges::needed(bits, stolen).any()),
            stolen,
            region,
            wheel_read,
        },
        visit,
        guard,
    ))
}

pub fn monitor(g: &Game, owner: Option<Owned>, now: usize) {
    // Don't hold any mod lock while invoking a game command.
    let Some(owned) = owner else {
        glass::clear();
        let mut state = STATE.lock();
        state.driving = false;
        state.wheels.interrupt();
        return;
    };
    let mut state = *STATE.lock();
    if state.owner != Some(owned) {
        glass::clear();
        state = State { owner, ..EMPTY };
        if let Some(approach) = APPROACH.lock().take() {
            let old = approach.driver_car;
            if now < approach.expires
                && owned.car == old.car
                && (!policy::valid_serial(old.serial) || owned.serial == old.serial)
            {
                state.wheels = approach.guard;
            }
        }
    }
    if state.driving && now < state.next {
        return;
    }
    let entered = !state.driving;
    state.driving = true;
    state.next = now.saturating_add(1000);
    let result = if vehicle_api::supported(g) {
        shop_filter::under_script_lock(g, || {
            inspect(g, owned, state, entered || state.previous.is_none())
        })
        .unwrap_or(Err(Failure::Script))
    } else {
        Err(Failure::Build)
    };
    match result {
        Err(reason) => {
            glass::clear();
            state.wheels.interrupt();
            if state.error != Some(reason) {
                viper::log!(
                    "PoliceRegistration: registered Valiant skipped: {:?}",
                    reason
                );
            }
            if reason == Failure::Readback {
                state.blocked = true;
            }
            state.error = Some(reason);
            state.next = now.saturating_add(2000);
        }
        Ok((report, visit, guard)) => {
            state.visit = visit;
            state.wheels = guard;
            if guard.inside() || guard.queued != Repair::default() {
                state.next = now.saturating_add(250);
            }
            let previous = state.previous;
            if let Some(old) = previous.filter(|x| x.requested.iter().any(|&p| p != 0)) {
                let took = old
                    .requested
                    .into_iter()
                    .zip(report.appearance.keep)
                    .all(|(expected, current)| expected == 0 || current == expected);
                viper::log!(
                    "PoliceRegistration: after Euroform original equipment readback={}",
                    took
                );
            }
            if matches!(report.spec, Spec::Restored | Spec::Declined) {
                state.blocked = true;
            }
            if entered || state.error.is_some() || previous != Some(report) {
                viper::log!(
                    "PoliceRegistration: registered Valiant spec={:?} kit={:08X} parts={} police={} law={:02X?} stolen={} law_ok={}",
                    report.spec, report.kit, report.total, report.police, report.law, report.stolen, report.law_ok
                );
                if entered
                    || previous.is_none_or(|x| {
                        x.appearance != report.appearance || x.examples != report.examples
                    })
                {
                    viper::log!(
                        "PoliceRegistration: Valiant livery/wheels/siren={:08X?} bumpers/tint/performance={:08X?} fitted options={:09X} equipped canard/splitter/front tint={:08X?}",
                        report.appearance.keep, report.appearance.mods, report.appearance.options, report.examples
                    );
                }
                if previous.is_some_and(|x| x.appearance.keep != report.appearance.keep) {
                    viper::log!(
                        "PoliceRegistration: protected equipment changed since prior sample"
                    );
                }
                if entered
                    || previous.is_none_or(|x| {
                        x.region != report.region
                            || x.wheel_read.map(|r| (r.wheels, r.face, r.extra, r.layout))
                                != report
                                    .wheel_read
                                    .map(|r| (r.wheels, r.face, r.extra, r.layout))
                    })
                {
                    if let Some(r) = report.wheel_read {
                        viper::log!(
                            "PoliceRegistration: rim snapshot zone={:?} style/tyre/tread/wall/size={:08X?} types={:08X?} colours={:08X?} respray={:08X?} layout={:08X} surfaces={}/18 full_colour={}",
                            report.region, &r.wheels[..5], &r.wheels[5..8], &r.wheels[8..11],
                            &r.wheels[11..], r.layout, r.face.iter().filter(|&&id| id != 0).count(), r.face == wheels::COLOURED
                        );
                        if r.extra != 0 || (r.face != wheels::BARE && r.face != wheels::COLOURED) {
                            viper::log!(
                                "PoliceRegistration: rim surface parts={:08X?} extra={:08X}",
                                r.face,
                                r.extra
                            );
                        }
                    } else {
                        viper::log!("PoliceRegistration: rim snapshot unavailable");
                    }
                }
            }
            state.previous = Some(report);
            state.error = None;
        }
    }
    *STATE.lock() = state;
}
