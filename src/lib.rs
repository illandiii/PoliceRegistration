#![no_std]
extern crate alloc;
mod glass;
mod names;
mod policy;
mod registered;
mod shop;
mod shop_filter;
mod tag_rule;
mod theft;
mod theft_rule;
mod traffic;
mod traffic_api;
mod valiant_rule;
mod vehicle_api;
mod wheels;
use viper::{commands::Args, Error, Game, Mod, Result, ScriptHandle};

viper::register!(register);

// Build 1.0.2.1. See README for mappings and confidence limits.
const SLOT: u64 = 0x5F92584040AFFA8B;
const TRACKER: u32 = 0x8C570222;
const EQUIPMENT: [u32; 4] = [0x290F4879, 0x89FF4ACF, 0x3DF45510, 0x6BB95519];
const SIREN: u64 = 0x2BD8340A7E0612F6;
const STOLEN: u64 = 0x14E9193CDDCCA2CF;
const RESPRAY: u64 = 0x83EC5DAEB55542D8;
const SET_STOLEN: u64 = 0x200DA36593CD037E;

fn flag(g: &Game, h: ScriptHandle, hash: u64) -> Result<bool> {
    let mut args = Args::new();
    args.handle(h);
    // SAFETY: private callers use only (entity handle) -> BOOL queries.
    Ok(unsafe { g.call_by_hash(hash, &args, 1) }
        .ok_or(Error::NotFound)?
        .bool())
}
fn item(g: &Game, h: ScriptHandle, slot: u32) -> Result<u32> {
    let mut args = Args::new();
    args.handle(h).u32(slot);
    // SAFETY: (vehicle handle, slot hash) -> item hash. Zero denotes an empty slot.
    let id = unsafe { g.call_by_hash(SLOT, &args, 1) }
        .ok_or(Error::NotFound)?
        .u32();
    if id == u32::MAX {
        Err(Error::NotFound)
    } else {
        Ok(id)
    }
}

fn register(m: &mut Mod) {
    m.on_unload(|g| {
        let glass = glass::unload(g);
        let shop = shop_filter::unload(g);
        let names = names::unload(g);
        glass.and(shop).and(names)
    });
    m.on_start(|g| {
        g.every(250, |g| {
            shop_filter::unfiltered(|| {
                names::monitor(g);
                theft::monitor(g);
            });
            shop_filter::monitor(g);
            Ok(viper::Flow::Continue)
        });
        Ok(())
    });
    m.description(
        "Police Registration 1.0.0 | Pegassi Tempesta Valiant | Pay 'n' Spray | Euroform",
    );
}
