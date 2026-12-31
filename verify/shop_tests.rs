//! Offline harness for shop.rs. All command responses are simulated.
#![allow(dead_code)]
extern crate alloc;
extern crate self as viper;
#[path = "../src/policy.rs"]
mod policy;
#[path = "../src/shop.rs"]
mod shop;
#[path = "../src/tag_rule.rs"]
mod tag_rule;
#[path = "../src/theft_rule.rs"]
mod theft_rule;
#[path = "../src/valiant_rule.rs"]
mod valiant_rule;
#[path = "../src/wheels.rs"]
mod wheels;
mod shop_filter {
    use super::*;
    pub use tag_rule::{KEY, PROBE};
    pub const COMMAND: u64 = 0x1A15286F2D390FFA;
    pub const KIT: u64 = 0xDE8970004F3DF5DE;
    pub const VARIANT: u64 = 0x3B68CCEB6494CEB8;
    pub const LEVEL: u64 = 0xF6740262543ACD06;
    pub const PURSUIT: u64 = 0xA2DB9D3C520E55C6;
    thread_local! {
        pub(super) static ACTIVE: Cell<Option<tag_rule::Access>> = const { Cell::new(None) };
        pub static PROBING: Cell<bool> = const {Cell::new(false)};
    }
    pub fn probe<T>(f: impl FnOnce() -> T) -> T {
        PROBING.set(true);
        let x = f();
        PROBING.set(false);
        x
    }
    pub fn sample() -> tag_rule::Access {
        tag_rule::Access {
            window: tag_rule::Window {
                car: CAR,
                driver: DRIVER,
                until: 180000,
            },
            scope: tag_rule::Scope {
                near: true,
                scripts: [42, 0, 0, 0, 0, 0, 0, 0],
                checked: 0,
                ..Default::default()
            },
            profile: tag_rule::identify(policy::TEMPESTA, 0xBADBDC96, 0, 0, 0).unwrap(),
            ped: 99,
            counts: [0; 4],
            other: [0; 4],
            shop_seen: 0,
            catalog: Default::default(),
        }
    }
    pub fn start(_g: &Game) {
        ACTIVE.set(Some(sample()));
    }
    pub fn hits(h: ScriptHandle) -> Option<[u32; 4]> {
        ACTIVE
            .get()
            .filter(|a| a.window.car == h.0)
            .map(|a| a.counts)
    }
    pub fn stop() {
        ACTIVE.set(None)
    }
    pub fn answer(v: u32, f: impl FnOnce(&mut tag_rule::Access, bool) -> u32) -> u32 {
        let Some(mut a) = ACTIVE.get() else { return v };
        let result = f(&mut a, PROBING.get());
        ACTIVE.set(Some(a));
        result
    }
    pub fn query(found: u8, car: [u64; 2], words: &[u64]) -> u32 {
        answer(found.into(), |a, probe| {
            let filtered = unsafe { a.window.answer(found, &car, words.as_ptr().cast(), 100) };
            if found != 0 && filtered == 0 && a.allows(1, 42, probe, 100) {
                0
            } else {
                found.into()
            }
        })
    }
}
use std::cell::Cell;
include!("host.rs");
const CAR: [u64; 2] = [6, 19];
const DRIVER: [u64; 2] = [1, 2];
const COQUETTE: u64 = 0x96F79E5E3405B7E9;
const RESPRAY: u64 = 0x83EC5DAEB55542D8;
struct Game {
    tempesta_item: u32,
    stars: u32,
    spec: u32,
    tagged: bool,
    passthrough: bool,
    resprayed: Cell<bool>,
}
impl Game {
    fn new() -> Self {
        shop_filter::stop();
        Self {
            tempesta_item: 0x30261540,
            stars: 0,
            spec: 0xBADBDC96,
            tagged: true,
            passthrough: false,
            resprayed: Cell::new(false),
        }
    }
    unsafe fn call_by_hash(&self, cmd: u64, args: &commands::Args, _len: u32) -> Option<Reply> {
        let a = &args.0;
        let v = match cmd {
            RESPRAY => {
                assert_eq!(a, &[6, 19, 1]);
                self.resprayed.set(true);
                0
            }
            0x1A15286F2D390FFA => {
                let words = std::slice::from_raw_parts(a[2] as *const u64, 6);
                assert_eq!(&words[0..5], &[0, 1, 4, 0, 0]);
                let found = u8::from(self.tagged && words[5] == shop_filter::KEY as u64);
                if self.passthrough {
                    found.into()
                } else {
                    if shop_filter::PROBING.get() {
                        shop_filter::query(found, [a[0], a[1]], words)
                    } else {
                        found.into()
                    }
                }
            }
            shop_filter::KIT => {
                shop_filter::answer(self.spec, |w, p| w.kit(self.spec, [a[0], a[1]], 0, p, 100))
            }
            shop_filter::LEVEL => {
                assert_eq!(a, &DRIVER);
                shop_filter::answer(self.stars, |w, p| w.wanted(self.stars, 99, 0, p, 100))
            }
            shop_filter::PURSUIT => {
                assert_eq!(a, &[1, 2, 1, 0]);
                shop_filter::answer(1, |w, p| w.pursuit(1, 99, (1, 0), 0, p, 100).into())
            }
            0x3B68CCEB6494CEB8 => match a[0] {
                0xBADBDC96 => 0x170DEDA6,
                0xC26DB349 => self.tempesta_item,
                _ => panic!("unexpected kit"),
            },
            _ => panic!("unexpected command {cmd:X}"),
        };
        Some(Reply(v))
    }
}
#[test]
fn only_single_positive_target_queries_count() {
    let g = Game::new();
    shop_filter::start(&g);
    let q = shop_filter::PROBE;
    let mut multi = q;
    multi[1] = 2;
    multi[5] |= 0xBBE92A6Fu64 << 32;
    let mut other = q;
    other[5] = 0xBBE92A6F;
    for (car, words) in [([6, 20], &q), ([7, 19], &q), (CAR, &multi), (CAR, &other)] {
        assert_eq!(shop_filter::query(1, car, words), 1);
    }
    assert_eq!(shop_filter::query(0, CAR, &q), 0);
    assert_eq!(
        shop_filter::probe(|| shop_filter::query(1, CAR, &shop_filter::PROBE)),
        0
    );
    assert_eq!(shop_filter::hits(ScriptHandle(CAR)), Some([0; 4]));
    assert_eq!(shop_filter::query(1, CAR, &q), 0);
    assert_eq!(shop_filter::hits(ScriptHandle(CAR)), Some([0, 1, 0, 0]));
    assert_eq!(q, shop_filter::PROBE);
    shop_filter::stop();
    assert_eq!(shop_filter::query(1, CAR, &q), 1);
}
#[test]
fn deadline_and_empty_arrays_pass_through() {
    let w = tag_rule::Window {
        car: CAR,
        driver: DRIVER,
        until: 120000,
    };
    let q = shop_filter::PROBE;
    let empty = [0u64; 2];
    unsafe {
        assert_eq!(w.answer(1, &CAR, empty.as_ptr().cast(), 1), 1);
        assert_eq!(w.answer(1, &CAR, q.as_ptr().cast(), 119999), 0);
        assert_eq!(w.answer(1, &CAR, q.as_ptr().cast(), 120000), 1);
    }
}
#[test]
fn stars_never_block_activation_or_get_cleared() {
    for stars in 0..=6 {
        let mut g = Game::new();
        g.stars = stars;
        shop_filter::start(&g);
        assert!(shop::probe(
            &g,
            ScriptHandle(CAR),
            ScriptHandle(DRIVER),
            shop_filter::sample().profile,
            Some(false)
        ));
        assert_eq!(g.stars, stars);
        assert_eq!(shop::fitted(&g, ScriptHandle(CAR)), Some(0xBADBDC96));
        assert_eq!(shop_filter::hits(ScriptHandle(CAR)), Some([0; 4]));
    }
}
#[test]
fn wanted_and_kit_only_change_for_correct_driver_car_and_script() {
    use tag_rule::{CIVILIAN, POLICE};
    let mut a = shop_filter::sample();
    for script in [0, 41, 43] {
        assert_eq!(a.kit(POLICE, CAR, script, false, 1), POLICE);
        assert_eq!(a.wanted(6, 99, script, false, 1), 6);
        assert_eq!(a.pursuit(1, 99, (1, 0), script, false, 1), 1);
    }
    assert_eq!(a.kit(POLICE, [6, 20], 42, false, 1), POLICE);
    assert_eq!(a.kit(17, CAR, 42, false, 1), 17);
    assert_eq!(a.wanted(4, 100, 42, false, 1), 4);
    assert_eq!(a.pursuit(1, 100, (1, 0), 42, false, 1), 1);
    assert_eq!(a.pursuit(1, 99, (2, 0), 42, false, 1), 1);
    assert_eq!(a.pursuit(1, 99, (1, 1), 42, false, 1), 1);
    assert_eq!(a.counts, [0; 4]);
    assert_eq!(a.kit(POLICE, CAR, 42, false, 1), CIVILIAN);
    assert_eq!(a.wanted(6, 99, 42, false, 1), 0);
    assert_eq!(a.pursuit(1, 99, (1, 0), 42, false, 1), 0);
    assert_eq!(a.counts, [1, 0, 1, 1]);
}
#[test]
fn far_away_stale_or_expired_pass_through() {
    let mut a = shop_filter::sample();
    a.scope.near = false;
    assert_eq!(a.wanted(3, 99, 42, false, 1), 3);
    a.scope.near = true;
    assert_eq!(a.wanted(3, 99, 42, false, 1000), 3);
    a.scope.checked = 179999;
    assert_eq!(a.wanted(3, 99, 42, false, 180000), 3);
    assert_eq!(a.wanted(3, 99, 42, true, 180000), 3);
    assert_eq!(a.counts, [0; 4]);
}
#[test]
fn washington_beach_shop_and_out_of_range() {
    use tag_rule::near_shop;
    assert!(near_shop(1480., 2145., 7.));
    assert!(near_shop(1832., 916., 4.));
    assert!(!near_shop(1480., 2145., 50.));
    assert!(!near_shop(1873., 1372., 3.));
    assert!(!near_shop(f32::NAN, 2145., 7.));
}

#[test]
fn failed_automatic_probe_leaves_car_unmodified() {
    let mut g = Game::new();
    g.passthrough = true;
    shop_filter::start(&g);
    assert!(!shop::probe(
        &g,
        ScriptHandle(CAR),
        ScriptHandle(DRIVER),
        shop_filter::sample().profile,
        Some(false)
    ));
    assert!(!g.resprayed.get());
}
#[test]
fn fleet_matches_only_its_own_kit_and_uses_its_own_base() {
    use tag_rule::{identify, FLEET};
    let mut seen = std::collections::BTreeSet::new();
    for &(model, kit, base) in FLEET {
        assert!(seen.insert(model));
        assert!(identify(model, base, 0, 0, 0).is_none());
        assert!(identify(model, 0, 0, 0, 0).is_none());
        assert!(identify(model, 0xFFFFFFFF, 0xE98F6CA0, 0xECEABCD5, 0).is_none());
        let fitted = if kit == 0 { base } else { kit };
        let profile = identify(model, fitted, 0xE98F6CA0, 0xECEABCD5, 0).unwrap();
        let mut a = shop_filter::sample();
        a.profile = profile;
        assert_eq!(a.kit(fitted, CAR, 42, false, 200), base);
        assert_eq!(a.kit(fitted, CAR, 17, false, 200), fitted);
        assert_eq!(a.kit(fitted, [1, 3], 42, false, 200), fitted);
    }
    // Pin the entire pre-cleanup list independently of any manual controls.
    let supported = [
        policy::TEMPESTA,
        COQUETTE,
        0xE72C86983FEF4C16,
        0xBF0A70C52349C98F,
        0x090032E09079F6FE,
        0xFDA9BEA1D416F987,
        0x813B4B530E463889,
        0x006FB8715D528CAE,
        0x4A107770FE63D53A,
        0x1E4C5B339626C217,
        0x1226EFAFEE3CCE80,
        0x0969E976D376E60B,
        0xAB8A9425D879B1C4,
        0x0BB9FDEFC4BDE3DB,
        0x96CED66C211414ED,
        0x9F29DF31FB88898F,
        0x6D2E53BDC0867BE1,
        0xBD6121AD56729DC4,
        0x4F973E5E23201EB3,
        0xEAA63C6E490A96D5,
    ];
    assert_eq!(seen, supported.into_iter().collect());
    assert!(identify(42, 0xBADBDC96, 0xE98F6CA0, 0xECEABCD5, 0).is_none());
}
#[test]
fn automatic_valiant_includes_slicktop_and_shared_kit() {
    use tag_rule::{identify, CIVILIAN, POLICE};
    assert!(identify(policy::TEMPESTA, POLICE, 0, 0, 0).is_some());
    assert!(identify(policy::TEMPESTA, CIVILIAN, 0xE98F6CA0, 0, 0x37691CAD).is_some());
    assert!(identify(policy::TEMPESTA, CIVILIAN, 0xE98F6CA0, 0, 0).is_none());
    assert!(identify(policy::TEMPESTA, CIVILIAN, 0, 0, 0x37691CAD).is_none());
    assert!(identify(policy::TEMPESTA, 0x40AAA8F5, 0xE98F6CA0, 0xECEABCD5, 0).is_none());
    assert!(identify(0x4F973E5E23201EB3, 0x4AA3E1C7, 0, 0, 0).is_none());
}

#[test]
fn actual_09_caller_ids_and_two_stars() {
    use tag_rule::{CIVILIAN, POLICE};
    let mut a = shop_filter::sample();
    a.scope.scripts = [0; 8];
    a.scope.record(37, 0x5B5EEFFE);
    a.scope.record(80, 0x71BD9CF7);
    assert_eq!(a.kit(POLICE, CAR, 37, false, 1), POLICE);
    assert_eq!(a.wanted(2, 99, 37, false, 1), 2);
    assert_eq!(a.wanted(2, 99, 80, false, 1), 2);
    assert!(a.scope.needs_lookup(79));
    a.scope.record(79, 0x9866AF61);
    assert!(!a.scope.needs_lookup(79));
    assert_eq!(a.pursuit(1, 99, (1, 0), 79, false, 3), 0);
    assert_eq!(a.wanted(2, 99, 79, false, 3), 0);
    assert_eq!(a.kit(POLICE, CAR, 37, false, 4), POLICE);
    assert!(a.allows(1, 79, false, 5));
    assert_eq!(a.kit(POLICE, CAR, 37, false, 6), CIVILIAN);
    assert_eq!(a.kit(POLICE, CAR, 79, false, 6), CIVILIAN);
    assert_eq!(a.kit(POLICE, CAR, 80, false, 6), POLICE);
    assert_eq!(a.kit(POLICE, [6, 20], 37, false, 6), POLICE);
    assert_eq!(a.pursuit(1, 99, (1, 0), 37, false, 6), 1);
    assert_eq!(a.wanted(2, 99, 37, false, 6), 2);
    assert_eq!(a.catalog.free_roam_kit_reads, 1);
    assert_eq!(a.counts, [1, 1, 1, 1]);
    a.scope.scripts = [0; 8];
    assert_eq!(a.kit(POLICE, CAR, 37, false, 7), POLICE);
}
#[test]
fn module_and_self_checks_do_not_open_catalog_scope() {
    use tag_rule::POLICE;
    let mut a = shop_filter::sample();
    a.scope.record(37, 0x5B5EEFFE);
    a.scope.record(79, 0xE47A9882);
    assert!(!a.scope.allows(79, 2));
    assert!(a.allows(1, 0, true, 2));
    assert_eq!(a.kit(POLICE, CAR, 37, false, 3), POLICE);
    assert_eq!(a.counts, [0; 4]);
}
#[test]
fn observed_item_requires_matching_kit_and_caller() {
    use tag_rule::{CIVILIAN, POLICE};
    let mut a = shop_filter::sample();
    a.scope.record(37, 0x5B5EEFFE);
    a.observe_item(CIVILIAN, 0x30261540, 42, true, 2);
    a.observe_item(POLICE, 0x170DEDA6, 42, false, 2);
    a.observe_item(CIVILIAN, 0x30261540, 37, false, 2);
    a.observe_item(CIVILIAN, 0x30261540, 51, false, 2);
    assert_eq!(a.catalog, Default::default());
    assert_eq!(a.kit(POLICE, CAR, 42, false, 3), CIVILIAN);
    a.observe_item(CIVILIAN, 0x30261540, 42, false, 3);
    a.observe_item(CIVILIAN, 0x30261540, 37, false, 3);
    assert_eq!(a.catalog.shop_item, Some(0x30261540));
    assert_eq!(a.catalog.free_roam_item, Some(0x30261540));
}

#[test]
fn valiant_uses_the_standard_registration_entry() {
    let mut g = Game::new();
    shop_filter::start(&g);
    let p = shop_filter::sample().profile;
    assert_eq!(tag_rule::TEMPESTA_REGISTRATION, 38_750);
    assert_eq!(shop::variant(&g, p.civilian), Some(tag_rule::TEMPESTA_ITEM));
    assert!(p.registration_matches(shop::variant(&g, p.civilian)));
    assert!(!p.registration_matches(None));
    for wrong in [0, 0x170DEDA6, u32::MAX, 0xE7F24DFC] {
        g.tempesta_item = wrong;
        assert!(!shop::probe(
            &g,
            ScriptHandle(CAR),
            ScriptHandle(DRIVER),
            p,
            Some(false)
        ));
    }
    assert!(!g.resprayed.get());
}
#[test]
fn tempesta_price_does_not_apply_to_other_models() {
    let p = tag_rule::identify(0x96F79E5E3405B7E9, 0x40AAA8F5, 0, 0, 0).unwrap();
    assert!(p.registration_matches(Some(0xE7F24DFC)));
    assert_ne!(p.civilian, tag_rule::CIVILIAN);
}

#[test]
fn euroform_is_separate_and_tempesta_only() {
    use tag_rule::{near_euroform, near_shop};
    assert!(!near_shop(-1155., -127., 1.));
    assert!(near_euroform(policy::TEMPESTA, -1155., -127., 1.));
    assert!(near_euroform(policy::TEMPESTA, -995., -127., 36.));
    assert!(!near_euroform(policy::TEMPESTA, -994., -127., 1.));
    assert!(!near_euroform(policy::TEMPESTA, -1155., -127., 37.));
    assert!(!near_euroform(COQUETTE, -1155., -127., 1.));
    assert!(!near_euroform(policy::TEMPESTA, -638., -253., 6.));
    assert!(tag_rule::identify(policy::TEMPESTA, tag_rule::CIVILIAN, 0, 0, 0).is_none());
}
#[test]
fn euroform_filters_vehicle_and_preserves_wanted_state() {
    let mut a = shop_filter::sample();
    a.scope.euroform = true;
    assert_eq!(
        a.kit(tag_rule::POLICE, CAR, 42, false, 100),
        tag_rule::CIVILIAN
    );
    assert_eq!(
        a.kit(tag_rule::POLICE, [3, 7], 42, false, 100),
        tag_rule::POLICE
    );
    assert_eq!(a.wanted(3, 99, 42, false, 100), 3);
    assert_eq!(a.pursuit(1, 99, (1, 0), 42, false, 100), 1);
}

#[test]
fn live_valiant_requires_matching_model_and_identity() {
    use policy::*;
    assert!(is_valiant(TEMPESTA, VALIANT_PRESET, false, 0, [0, 0]));
    assert!(is_valiant(TEMPESTA, 0, true, 0, [0, 0]));
    assert!(is_valiant(TEMPESTA, 0, false, POLICE_SOUND, VALIANT_TRIM));
    assert!(!is_valiant(
        COQUETTE,
        VALIANT_PRESET,
        true,
        POLICE_SOUND,
        VALIANT_TRIM
    ));
    assert!(!is_valiant(TEMPESTA, 0, false, POLICE_SOUND, [0, 0]));
    assert!(!is_valiant(TEMPESTA, 0, false, 0, VALIANT_TRIM));
    assert_eq!(live_label(0x30261540, true, VALIANT_LABEL), VALIANT_LABEL);
    assert_eq!(live_label(0x30261540, false, VALIANT_LABEL), 0x30261540);
    assert_eq!(live_label(0x75C53988, true, VALIANT_LABEL), 0x75C53988);
}

#[test]
fn names_follow_the_active_translation() {
    use policy::*;
    for label in VALIANT_LABELS {
        for default in MODEL_NAMES {
            assert_eq!(live_label(default, true, label), label);
            assert_eq!(live_label(default, false, label), default);
        }
        // Neither the manufacturer nor a player name is a default model.
        for other in [0x2045ABE8, 0x75C53988] {
            assert_eq!(live_label(other, true, label), other);
        }
    }
    assert!(!matches_row(MODIFIED_PRESET, 21, 0));
    assert!(!matches_row(MODIFIED_PRESET, 21, 22));
    assert!(matches_row(MODIFIED_PRESET, 21, 21));
    assert_eq!(live_label(LEGACY_LABEL, true, VALIANT_LABEL), VALIANT_LABEL);
    assert_eq!(live_label(LEGACY_LABEL, false, VALIANT_LABEL), LEGACY_LABEL);
}

#[test]
fn phone_default_valiant_label_changes_only_first_name_word() {
    use policy::*;
    for (preset, observed) in [(VALIANT_PRESET, 0), (0, 456), (REGISTERED_PRESET, 456)] {
        let mut words = [456, 0, 0, 789, 32, 1, 100, preset];
        assert!(label_copy(&mut words, observed, VALIANT_LABEL));
        assert_eq!(words, [456, VALIANT_LABEL, 0, 789, 32, 1, 100, preset]);
        assert!(!label_copy(&mut words, observed, VALIANT_LABEL));
    }
}

#[test]
fn phone_keeps_custom_names_and_other_vehicles() {
    use policy::*;
    for (serial, observed, first, second, preset) in [
        (456, 456, 0x75C53988, 0, VALIANT_PRESET),
        (456, 456, 0, 0x67B49D67, VALIANT_PRESET),
        (456, 456, 0, 0, 0x1234),
        (456, 789, 0, 0, 0),
        (0, 0, 0, 0, 0),
        (u32::MAX, u32::MAX, 0, 0, 0),
    ] {
        let original = [serial, first, second, 123, 32, 1, 100, preset];
        let mut copy = original;
        assert!(!label_copy(&mut copy, observed, VALIANT_LABEL));
        assert_eq!(original, copy);
    }
}

#[test]
fn log_regression_registered_car_baseline_label_and_presets() {
    use policy::*;
    assert_eq!(live_label(0x1044926F, true, VALIANT_LABEL), VALIANT_LABEL);
    assert_eq!(live_label(0x1044926F, false, VALIANT_LABEL), 0x1044926F);
    for label in VALIANT_LABELS {
        for first in [0, MODEL_NAME, 0x30261540, 0x5F3A5BE2, 0xD5909937] {
            let original = [9, first, 0, 7, 32, 123, 332, 0xC88C943D];
            let mut row = original;
            assert!(!label_copy(&mut row, 0, label));
            assert!(!label_copy(&mut row, 1234, label));
            assert_eq!(row, original);
            assert!(label_copy(&mut row, 9, label));
            assert!(!label_copy(&mut row, 9, label));
            assert_eq!(row, [9, label, 0, 7, 32, 123, 332, 0xC88C943D]);
            assert!(!assign_name(first, 22, label));
            assert!(!assign_name(0, 0, 0x44444444));
            assert!(!assign_name(0x1234, 0, label));
        }
    }
}

#[test]
fn garage_serial_history_is_bounded_and_ignores_sentinels() {
    let mut ids = valiant_rule::Serials::<3>::new();
    for x in [0, u32::MAX, 1, 2, 3, 3, 3, 2] {
        ids.remember(x)
    }
    assert!(ids.contains(1) && ids.contains(2) && ids.contains(3));
    assert!(!ids.contains(0) && !ids.contains(u32::MAX));
    ids.remember(4);
    assert!(!ids.contains(1) && ids.contains(4));
}

#[test]
fn registered_law_flags_never_authorize_unregistered_cars() {
    use valiant_rule::*;
    let a = Owned {
        car: [10, 5],
        serial: 123,
    };
    assert!(a.confirmed(true));
    // A serial alone, as on the parked Valiant, proves nothing.
    assert!(!a.confirmed(false));
    for serial in [0, u32::MAX] {
        assert!(!Owned { serial, ..a }.confirmed(true));
    }
    assert!(!Owned { car: [0, 0], ..a }.confirmed(true));
    for bits in 0..=u8::MAX {
        let changes = LawChanges::needed(bits, bits & 8 != 0);
        assert_eq!(changes.influence, bits & 0x40 == 0);
        assert_eq!(changes.wanted, bits & 4 == 0);
        assert_eq!(changes.stolen, bits & 8 != 0);
        assert_eq!(changes.any(), bits & 0x4c != 0x44);
    }
}

#[test]
fn switch_requires_the_base_item_and_complete_police_equipment() {
    use tag_rule::{CIVILIAN, POLICE, TEMPESTA_ITEM};
    use valiant_rule::*;
    let keep = [
        policy::VALIANT_TRIM[1],
        0,
        123,
        456,
        789,
        0,
        0,
        0x5D95D924,
        policy::POLICE_SOUND,
        policy::VALIANT_TRIM[0],
        0,
    ];
    let a = Appearance {
        keep,
        mods: [0; MOD_SLOTS.len()],
        options: 0,
    };
    let item = Some(TEMPESTA_ITEM);
    assert!(a.can_switch(POLICE, item, &keep));
    for kit in [0, CIVILIAN, u32::MAX, 0x40AAA8F5] {
        assert!(!a.can_switch(kit, item, &keep));
    }
    for variant in [None, Some(0), Some(0x170DEDA6)] {
        assert!(!a.can_switch(POLICE, variant, &keep));
    }
    for i in [0, 2, 3, 4, 7, 8, 9] {
        let mut incomplete = keep;
        incomplete[i] = 0;
        assert!(!a.can_switch(POLICE, item, &incomplete));
    }
    for i in [0, 8, 9] {
        let mut ordinary = a;
        ordinary.keep[i] = 0;
        assert!(!ordinary.can_switch(POLICE, item, &keep));
    }
}

#[test]
fn catalog_finds_body_and_glass_items_using_their_individual_slots() {
    use std::collections::{BTreeMap, BTreeSet};
    use valiant_rule::*;
    let mut groups = BTreeMap::<u32, Vec<u32>>::new();
    let mut keys = BTreeMap::new();
    let roof = 0xB95297DD;
    for (i, id) in TEMPESTA_OPTIONS.into_iter().chain(FRONT_TINTS).enumerate() {
        let slot = if id == roof {
            KEEP_SLOTS[10]
        } else {
            1 + (i % 7) as u32
        };
        assert!(keys.insert(id, slot).is_none());
        groups.entry(slot).or_default().push(id);
    }
    let mut reads = BTreeSet::new();
    let report = compare_catalog(
        |id| keys.get(&id).copied(),
        |slot| {
            assert!(reads.insert(slot));
            groups.get(&slot).cloned()
        },
    );
    assert_eq!(report.body, 36);
    assert_eq!(report.tints, 3);
    assert_eq!(reads.len(), 8);
    assert!(report.unresolved.is_empty());
    assert!(report.absent.is_empty());
    assert_eq!(report.shared, vec![roof]);
}

#[test]
fn missing_catalog_slots_are_distinct_from_absent_parts() {
    use valiant_rule::*;
    let mut reads = 0;
    let report = compare_catalog(
        |id| {
            if id == TEMPESTA_OPTIONS[0] {
                None
            } else if FRONT_TINTS.contains(&id) {
                Some(2)
            } else {
                Some(1)
            }
        },
        |slot| {
            reads += 1;
            (slot == 1).then(|| TEMPESTA_OPTIONS[2..].to_vec())
        },
    );
    assert_eq!(reads, 2);
    assert_eq!(report.body, 34);
    assert_eq!(report.tints, 0);
    assert_eq!(report.absent, [TEMPESTA_OPTIONS[1]]);
    assert_eq!(report.unresolved[0], TEMPESTA_OPTIONS[0]);
    assert_eq!(&report.unresolved[1..], &FRONT_TINTS);
    assert!(report.shared.is_empty());
}

#[test]
fn registered_base_kit_keeps_euroform_and_registration_probes_working() {
    let mut g = Game::new();
    g.spec = tag_rule::CIVILIAN;
    g.stars = 2;
    let profile = tag_rule::identify(
        policy::TEMPESTA,
        g.spec,
        policy::POLICE_SOUND,
        policy::VALIANT_TRIM[0],
        policy::VALIANT_TRIM[1],
    )
    .unwrap();
    assert_eq!(profile.fitted, profile.civilian);
    for euroform in [false, true] {
        let mut a = shop_filter::sample();
        a.profile = profile;
        a.scope.euroform = euroform;
        shop_filter::ACTIVE.set(Some(a));
        assert!(shop::probe(
            &g,
            ScriptHandle(CAR),
            ScriptHandle(DRIVER),
            profile,
            Some(false)
        ));
        assert_eq!(shop_filter::query(1, CAR, &shop_filter::PROBE), 0);
        assert_eq!(shop_filter::query(1, [6, 20], &shop_filter::PROBE), 1);
        assert_eq!(
            a.wanted(2, 99, 42, false, 100),
            if euroform { 2 } else { 0 }
        );
        assert_eq!(a.pursuit(1, 99, (1, 0), 42, false, 100), u8::from(euroform));
        assert_eq!(g.stars, 2);
        shop_filter::stop();
    }
}

#[test]
fn workshop_recovery_requires_nonempty_upgrade_and_matching_outside_samples() {
    use valiant_rule::*;
    let before = Appearance {
        keep: [
            policy::VALIANT_TRIM[1],
            0,
            123,
            456,
            789,
            0,
            0,
            0x5D95D924,
            policy::POLICE_SOUND,
            policy::VALIANT_TRIM[0],
            0,
        ],
        mods: [111; MOD_SLOTS.len()],
        options: 0,
    };
    let mut lost = before;
    lost.keep[2] = 0;
    lost.mods[0] = 0;
    let mut visit = None;
    let none = [0; KEEP_SLOTS.len()];
    for (inside, reading) in [(true, before), (false, lost), (false, lost)] {
        assert_eq!(Visit::sample(&mut visit, Some(inside), true, reading), none);
    }
    assert!(visit.is_none());
    let mut changed = lost;
    changed.mods[0] = FRONT_CANARDS[0];
    for (inside, reading) in [(true, before), (false, lost), (false, changed)] {
        assert_eq!(Visit::sample(&mut visit, Some(inside), true, reading), none);
    }
    let mut only_wheel = none;
    only_wheel[2] = 123;
    assert_eq!(
        Visit::sample(&mut visit, Some(false), true, changed),
        only_wheel
    );
    assert_eq!(Visit::sample(&mut visit, Some(false), true, changed), none);
}

mod theft {
    use super::theft_rule::*;

    const STOLEN_CAR: Facts = Facts {
        registry: Registry::NoSerial,
        mission: Some(false),
        law: Some(8),
        shop: Some(false),
        stars: Some(0),
        police_off: Some(false),
        loaded_for: LOADED,
        seated_for: SETTLE,
        missing_for: 0,
    };

    #[test]
    fn a_report_needs_every_fact_known_and_no_registration() {
        use Registry::*;
        let maybe = [None, Some(false), Some(true)];
        let mut reports = 0;
        for registry in [Owned, NoSerial, NotOwned, Unknown] {
            for law in core::iter::once(None).chain((0..=255).map(Some)) {
                for (mission, shop, police_off) in maybe
                    .iter()
                    .flat_map(|&a| maybe.map(|b| (a, b)))
                    .flat_map(|(a, b)| maybe.map(|c| (a, b, c)))
                {
                    for stars in [None, Some(0), Some(1), Some(2), Some(6)] {
                        for time in [0, 1499, 2999, LOADED] {
                            let f = Facts {
                                registry,
                                mission,
                                law,
                                shop,
                                stars,
                                police_off,
                                loaded_for: time,
                                seated_for: time,
                                missing_for: time,
                            };
                            let expected = matches!(registry, NoSerial | NotOwned)
                                && mission == Some(false)
                                && law.is_some_and(|bits: u8| bits & 0x44 == 0)
                                && shop == Some(false)
                                && stars.is_some_and(|n| n < 2)
                                && police_off == Some(false)
                                && time == LOADED;
                            let verdict = judge(&f);
                            assert_eq!(verdict == Verdict::Report, expected, "{f:?}");
                            if registry == Owned {
                                assert_eq!(verdict, Verdict::Leave(Why::Registered));
                            }
                            reports += usize::from(expected);
                        }
                    }
                }
            }
        }
        assert_eq!(reports, 2 * 64 * 2);
    }

    #[test]
    fn waiting_times_and_order_of_reasons() {
        let with = |change: fn(&mut Facts)| {
            let mut f = STOLEN_CAR;
            change(&mut f);
            judge(&f)
        };
        use Verdict::*;
        assert_eq!(with(|_| ()), Report);
        assert_eq!(with(|f| f.seated_for -= 1), Wait(Why::Settling));
        assert_eq!(with(|f| f.loaded_for -= 1), Wait(Why::Settling));
        let missing = |f: &mut Facts| f.registry = Registry::NotOwned;
        assert_eq!(with(missing), Wait(Why::Settling));
        assert_eq!(
            with(|f| (f.registry, f.missing_for) = (Registry::NotOwned, MISSING)),
            Report
        );
        // A mission excuses the vehicle even while its owner is unknown.
        assert_eq!(
            with(|f| (f.registry, f.mission) = (Registry::Unknown, Some(true))),
            Leave(Why::Mission)
        );
        assert_eq!(with(|f| f.shop = Some(true)), Wait(Why::AtShop));
        assert_eq!(with(|f| f.stars = Some(2)), Leave(Why::AlreadyWanted));
        assert_eq!(with(|f| f.police_off = Some(true)), Leave(Why::PoliceOff));
        assert_eq!(with(|f| f.law = Some(4)), Leave(Why::ExemptByGame));
    }

    #[test]
    fn judged_vehicles_are_remembered_by_full_handle() {
        let mut judged = Judged::NEW;
        judged.add([0, 9]);
        assert!(!judged.contains([0, 0]) && !judged.contains([0, 9]));
        judged.add([1, 7]);
        judged.add([1, 7]);
        assert!(judged.contains([1, 7]) && !judged.contains([1, 8]));
        for n in 2..=32 {
            judged.add([n, 7]);
        }
        assert!(judged.contains([1, 7]) && judged.contains([32, 7]));
        judged.add([33, 7]);
        assert!(!judged.contains([1, 7]) && judged.contains([2, 7]));
    }

    #[test]
    fn points_never_select_a_default_or_overflow() {
        assert_eq!(points(180, 0), Some(180));
        assert_eq!(points(180, 179), Some(1));
        for (threshold, score) in [(180, 180), (180, 300), (0, 0), (-1, 0), (180, -1)] {
            assert_eq!(points(threshold, score), None);
        }
        assert_eq!(points(40_000, 0), None);
        assert_eq!(points(i32::MAX, 0), None);
        assert_eq!(points(i32::MIN, i32::MAX), None);
    }

    #[test]
    fn crime_object_matches_the_bytes_run_through_the_game_code() {
        // gameplay_checks.py gives this same file to the real REPORT_CRIME.
        let expected: Vec<u8> = include_str!("crime_report.hex")
            .split_whitespace()
            .map(|b| u8::from_str_radix(b, 16).unwrap())
            .collect();
        for _ in 0..8 {
            let crime = Box::new(Crime::new([6, 19], 180));
            let object = crime.object();
            assert_eq!(object as usize % 16, 8);
            // SAFETY: the header and all 0x98 bytes of fields.
            let bytes = unsafe { std::slice::from_raw_parts(object, expected.len()) };
            assert_eq!(bytes, expected);
        }
        assert_eq!(expected.len(), 0xA0);
    }
}
