//! Automatic shop access for build 1.0.2.1.
use super::{shop_filter, RESPRAY};
use viper::{commands::Args, Error, Game, Result, ScriptHandle};

use crate::tag_rule::Profile;
const KIT: u64 = shop_filter::KIT;
const ANY_TAG: u64 = shop_filter::COMMAND;
fn value(g: &Game, h: ScriptHandle, command: u64) -> Option<u32> {
    let mut args = Args::new();
    args.handle(h);
    // SAFETY: private callers use (entity handle) -> 32-bit value.
    unsafe { g.call_by_hash(command, &args, 1) }.map(|v| v.u32())
}

pub fn fitted(g: &Game, h: ScriptHandle) -> Option<u32> {
    value(g, h, KIT)
}
pub fn tag(g: &Game, h: ScriptHandle, id: u32) -> Option<bool> {
    // One-element script array. This build reads count at +8, stride at
    // +16 and the first u32 at +40. The command only reads the array.
    let query = [0u64, 1, 4, 0, 0, id as u64];
    let mut args = Args::new();
    let data = if id == shop_filter::KEY {
        &shop_filter::PROBE
    } else {
        &query
    };
    args.handle(h).ptr(data.as_ptr());
    // SAFETY: the aligned array lives through this synchronous query.
    unsafe { g.call_by_hash(ANY_TAG, &args, 1) }.map(|v| v.bool())
}

pub fn variant(g: &Game, kit: u32) -> Option<u32> {
    if kit == 0 {
        return None;
    }
    let mut args = Args::new();
    args.u32(kit);
    // SAFETY: _GET_ITEM_VARIANT takes a single kit hash and returns a u32.
    unsafe { g.call_by_hash(shop_filter::VARIANT, &args, 1) }.map(|v| v.u32())
}

pub fn probe(
    g: &Game,
    h: ScriptHandle,
    driver: ScriptHandle,
    profile: Profile,
    control: Option<bool>,
) -> bool {
    let mut args = Args::new();
    args.handle(driver).u32(1).bool(false);
    let (kit, tagged, other, level, pursuit, source_item, mapped_item) = shop_filter::probe(|| {
        let kit = value(g, h, KIT);
        (
            kit,
            tag(g, h, shop_filter::KEY),
            tag(g, h, 0xBBE92A6F),
            value(g, driver, shop_filter::LEVEL),
            // SAFETY: the shop passes (player ped, faction type 1, false).
            unsafe { g.call_by_hash(shop_filter::PURSUIT, &args, 1) }.map(|v| v.bool()),
            variant(g, profile.fitted),
            kit.and_then(|k| variant(g, k)),
        )
    });
    viper::log!(
        "PoliceRegistration: test reads kit={:08X?} tag={:?} control={:?} stars={:?} pursuit={:?}",
        kit,
        tagged,
        other,
        level,
        pursuit
    );
    viper::log!(
        "PoliceRegistration: probe catalog source={:08X?} shop={:08X?}",
        source_item,
        mapped_item
    );
    if !profile.registration_matches(mapped_item) {
        viper::log!("PoliceRegistration: Tempesta registration item mismatch, expected 30261540");
        return false;
    }
    if profile.model == crate::policy::TEMPESTA {
        viper::log!("PoliceRegistration: standard Tempesta registration target ${} (expected, final quote from shop)",crate::tag_rule::TEMPESTA_REGISTRATION);
    }
    kit == Some(profile.civilian)
        && tagged == Some(false)
        && control.is_some()
        && other == control
        && level == Some(0)
        && pursuit == Some(false)
}

pub fn request_respray(g: &Game, h: ScriptHandle) -> Result<()> {
    let mut args = Args::new();
    args.handle(h).bool(true);
    // SAFETY: SET_CAN_RESPRAY_VEHICLE(vehicle, BOOL).
    if unsafe { g.call_by_hash(RESPRAY, &args, 0) }.is_none() {
        return Err(Error::NotFound);
    }
    Ok(())
}
