# Pegassi Tempesta Valiant verification

Police Registration 1.0.0 · GTA VI story build 1.0.2.1 · VIper 0.3.12 · 24 December 2026

## Display and delivery

The 0.15.0 session showed eight matched, renamed copies at 42 s. The first language check ran at 658 s, after the player entered a vehicle. It rejected the previous initial label `1A685B97`, accepted `57A501E7` and `F7377A50`, and read the first live nickname back as `57A501E7`. The user subsequently confirmed **Tempesta Valiant** in the Italian phone UI. A repair may have refreshed the entry. The log cannot establish whether the repair was necessary or whether a specific slot has already stored the corrected word.

The first script context probes text before installing the five read hooks. Since version 0.17 the plugin returns a single validated model key to both Scooter Bros and the live name query. GTA supplies the make separately. The expected Italian model is **Tempesta Valiant** and the combined title is **Pegassi Tempesta Valiant**. The plugin leaves the game's text table intact and preserves custom nicknames. Simulated tests exercise first entry, parked cars, missing text, delivery, repeated reloads with older keys and language changes.

The vehicle converter at `019AC230` copies the vehicle serial, the two names and the preset into a temporary managed object. Only the word at `+18` can change. Identity uses the dedicated preset, a known old variant-only label or a confirmed serial for the observed default and modified presets. The HUD can check the fitted standout part in the stock Tempesta handler before the first driver sample. The live nickname follows the game's [decorator setter](https://github.com/Kieron-Austin/GTA6-Decompiled-Scripts/blob/65fc5aa9a23cd75c3e4c6b5c67b35124573bac13/prog3_48391b87.c#L1374-L1401). There is no save-file writer or forced save.

## Traffic and lights

In the same session the registered vehicle showed `police=false`, kit `C26DB349`, roof bar `5D95D924` and sound `E98F6CA0`. A [Save Garage player](https://github.com/NotHGM/save-garage/issues/202#issuecomment-7592937682) reported that an ordinary kit kept the lights but lost the traffic response.

On this build two input paths at `03822643` and `0382273C` pass the police test or the model exception as the fourth argument to `019B8030`. The lamps can switch on even if this argument is false. The yield check looks up a list of entity IDs and rejects an excluded source at `0513B393`. The log's `filtered` field reads the traffic predicate itself: flag 67 of the vehicle AI component and bits `04` and `08` of the vehicle audio component. The plugin lifts neither.

Up to 0.17 this document said that the flag 67 set by the [delivery script](https://github.com/Kieron-Austin/GTA6-Decompiled-Scripts/blob/65fc5aa9a23cd75c3e4c6b5c67b35124573bac13/prog5_08d17348.c#L1757498-L1757508) was the one drivers test. That was wrong. VISE 0.9.8 lists `SET_TRANSPORT_CONFIG_FLAG` under the access component read through `04EB3780` (its G3F), while the predicate reads the AI component behind `04E24670` (its C11). The two getters use different table entries, which the CPU test now checks on the game file. The 0.17 log agrees: `flag67=true` and `filtered=false` in the same sample, five times out of five. The earlier test had put both components at one address and hid the mistake.

In the 0.17 session of 24 December the registered Valiant was driven from 7033 s without a single traffic line, and the user reported that nobody moved. From 7483 s the same car with the same kit, sound and roof bar sent the request five times and was listed in four of them. The lights stayed on for 0.3 to 5.2 seconds each time. The only remaining conditions between the two were the lamps and the mission check, and 0.17 logged neither. The stock switch at `019B8030` has no mission condition, so 0.18 drops it for traffic and logs every reason for not asking. The cause of the first drive remains an inference.

None of the four list readers, the shared check at `0513B330` or the yield behaviour at `00271470` calls the police test or the law tag query on the source. The shared check asks for a source that is not filtered, within 150 m, with a road link that overlaps the driver's own lanes.

The stock request builders `019B8420` and `019B8F10` use the same deferred events as a normal siren transition. The plugin checks membership before requesting a missing entry and rechecks after the engine processes it. It leaves existing entries alone and cleans up its own changes on exit, while checking the vehicle ID and serial. The tests execute the local input decisions, switch logic, access flag calls, traffic exclusion, road link test and bounded list callbacks against synthetic components. They simulate hardware, object pools and event scheduling. This does not confirm the response of nearby drivers in a live world.

## Police reaction

In the 0.14.0 log a freshly taken Valiant showed `serial=true inventory=false registered=true`, followed by law flags `44` and `stolen=false`. The mod had accepted the serial alone while the stolen flag was still clear. It then set the two exemptions and kept clearing the stolen flag. With bit `04` set, the stock theft check at `04FC0DB0` answers that no crime took place. Four older logs without the exemption show the same theft with `stolen=true` and two stars, later lost while still in the car. Every registered car in the 0.12, 0.13 and 0.14 logs matched the inventory, so the match is now always required.

The stock event for taking any police vehicle waits for a witness. No preserved log covers another police model, so this part of the diagnosis comes from the code alone.

The report uses `REPORT_CRIME` with the same crime and options as four stock scripts. Field `92` makes it apply at once. The native reads the criminal at offset `24` and loads the coordinates with an aligned instruction, so the object is 16-byte aligned.

## Window tint

In the 0.13.0 log the registered Valiant on kit `C26DB349` changed its four glass selectors and three tint channels as the player scrolled. The player saw no change in the glass. The seven fitted IDs match the stock recipes for Front 20% Back 50%, Limo, Blue and Cyan. Two parent recipes expand into those seven items and do not need to be fitted themselves.

The installed build's vehicle metadata has 89 traits on the Tempesta chassis (`5CB36189`) and four on the Valiant chassis (`A54C4888`). Only the civil chassis includes the following five window bindings. The police body and siren mount must stay in place.

| Binding | Group | Priority | Glass indices |
| --- | --- | --- | --- |
| ECDB0E28 | 84FC20A8 | 1 | All four |
| 7B10BBDE | 4A4780D9 | 2 | 0, windscreen |
| 2E44C03E | 3156AA4F | 2 | 1, front sides |
| 66337E04 | C181E2DC | 2 | 2, rear windscreen |
| 7EED8DBC | EA83BF97 | 2 | 3, rear sides |

The plugin verifies the game build and original call at `0377A528`. It forwards all eight arguments to the stock collector. Only for the active ECS ID, civilian kit and sole Valiant chassis can it append missing stock definitions to the builder's temporary 256-entry list. The code checks selector types, colour channels, window flags, priorities, indices and remaining capacity before writing. It caches the entity ID and catalogue row, with no retained pointers to a vehicle or descriptor. The game sorts and applies the selection. No model, item database, installed part, price or save file is edited for this correction.

A fully equipped car can arrive before the first driver check. On activation the mod can issue the stock appearance update request (`00676490`) once, with pending changes and incomplete tints excluded. The game queues a material rebuild. The optional update has its own build checks.

`skip_mask` combines hexadecimal flags across a sampling interval. A transient skip during a shop rebuild can be normal.

| Bit | Reason |
| --- | --- |
| 01 | Kit, target or chassis changed |
| 02 | Unexpected temporary lists |
| 04 | Missing, duplicate or unrecognized window selectors |
| 08 | Conflicting bindings |
| 10 | Insufficient capacity |
| 20 | Stock definition changed or unavailable |

## Wheel diagnosis

In the December 21 screenshot at 17:37 the spokes appear grey. The driver reported that paint changed only the centre. The 0.12.0 log identified Euroform on this visit. The fix covers both Euroform and Pay 'n' Spray. On the registered Valiant the log showed 126 fitted parts before a transient 137, then 111 with the livery back in place. The original slot reads for the wheels and roof bar had already returned zero at 126. Counts alone do not identify the 15 missing parts.

The local 1.0.2.1 item catalogue resolves 124 of the 126 part IDs in the Valiant reference. The results are in `registry/valiant_slots.json` in the source tree. The rim `3074256E` uses `5FBD8E4D`, the tyre `56544852` uses `85BE39BE` and the siren bar `5D95D924` uses `3B15E7E2`. The previous probes read wheel position, tyre preset and accessory roof lights. The stock Valiant has separate finish, colour and respray records across three channels. Its 126 reference IDs do not include a full surface layout.

The 0.12.0 log also showed the normal kit, 36 of 36 body and accessory items, three of three front tints and a successful vehicle flag check. The Italian installation accepted localized label `57A501E7`. These readings alone cannot confirm the displayed phone text or the response of an officer in traffic.

## What was tested

The Rust suites run 33 shop and policy tests and 53 simulated gameplay scenarios. Python runs 22 gameplay, 12 glass, nine traffic and four display checks. The loader and package checks run separately. No gameplay test uses a running game or a player save.

Version 0.17 removes the teleport, the experimental ownership action and their prompts. The startup timer, monitor order and cleanup callbacks match 0.16. The VIper 0.3.12 runtime stores the startup callbacks separately from hotkeys and runs the timer queue even with zero actions. The loader test checks that the plugin still exports its early registration entry and that the obsolete command names are absent.

## Checks and boundaries

| Area | Evidence |
| --- | --- |
| Registration and shops | The policy tests cover ordinary cars, service areas, the $38,750 registration target and a Valiant returning to Euroform on the base kit. |
| Existing registrations | The actual monitor ran against a simulated VIper host. Tests cover a delivery serial, inventory match, stale theft flag, a late language load, a delayed nickname reset, custom names, a disconnected script and vehicle changes. |
| Game compatibility | The executable header, ten shop and name call targets, vehicle-only copy offsets, command IDs and runtime guards were checked against this installation. |
| Part retention | The stock selector ran in CPU emulation on an isolated test vehicle with all 126 unique part IDs from the [published Valiant configuration](https://github.com/NotHGM/save-garage/blob/ebad89a7f68daa5a670082b6d8c63e228e199aa1/engine/garagepolicevariants.py#L141-L181). The part IDs, both preset fields and police classification survived. |
| Euroform | The stock slot reader and both item enumerators followed the new kit. Choosing Angular Double Canards and a tint queued the two new items, the two corresponding removals and refresh calls. |
| Window tint | The compiled Rust callback ran between the original collector and the game’s sorting, matching and window material routines in CPU emulation. The Valiant alone produced four empty outputs. With the callback, every one of the 28 recipes matched the civilian car on all four outputs. The 28 recipes produced 27 distinct combinations. Factory Window Tint 6 matches Front 20% Back 50%. |
| Cancellation and isolation | Limo, Blue and Cyan followed by cancel returned to the starting values. The test with 126 vehicle part IDs preserved the input records. Other tests cover wrong car, changed kit, damaged donor data, invalid list headers, duplicate bindings, exact capacity, insufficient capacity, a changed branch, clearing the target and unloading. The initial request set only the stock update bit and fired the simulated component notification. |
| Other modifications | Each of the 36 named Tempesta body and accessory IDs matched the asset name and the local Kerosene registry. With separate synthetic slot groups, both game enumerators returned the expected parts and the stock add command queued each part independently without removing equipment. The live catalog probe checks actual slots and logs potential conflicts. |
| Equipment recovery | The monitor handled each of those 36 IDs and six performance slots independently. Tests cover canceled previews, removals, lost trim, pending changes, occupied slots, a different registration and a failed kit readback. With simulated empty slots the stock add command queued the previous items without any removal requests. |
| Police | With vehicle influence enabled, two stock checks continued into detection. With it disabled, both took their skip branches. Readback tests preserved an unrelated vehicle bit. The simulated player's two stars stayed unchanged. |
| Police reaction | Simulated drives cover an unregistered Valiant and other models, registered cars, lost stars, re-entry, respawn, missions, cutscenes, shops, late inventory, registration while seated, disabled police and a refused report. The exact bytes built by the mod ran through the stock crime reader and its "apply now" test in CPU emulation. Twelve deliberate mistakes in copies of the source each made at least one test fail. Officers, dispatch and the resulting stars were not run outside the game. |
| Wheel recovery | A simulated 126 to 137 to 111 rebuild tests the hypothesis of lost wheel items at both shops. The monitor waits for settled samples and skips occupied slots. Cases include initial registration, a damaged older car, a different serial, a canceled preview, custom parts and a partially lost surface layout. |
| Wheel colour | The emulator passes the 1.0.2.1 Color fill recipe through the stock fit routine on synthetic definitions. The game enumerated and queued all 18 child surfaces, zero removals and no parent item. A seven-item colourway and a respray-only change are separate monitor tests. |
| Packaging | VIper checks the DLL and game header. Five independent child processes load the staged DLLs with a shared temporary VIper cache. Renaming the physical plugin between launches to simulate Vodka's enabled, disabled, enabled, off and enabled states produced 1, 0, 1, 0 and 1 plugin mappings. |

Vehicle objects, allocation, script replies and renderer notifications use test doubles. The glass tests use vehicle metadata read from the local game, synthetic objects and an identity lookup for the final material IDs. The emulator supplies two SIMD byte operations. The isolated test DLL has no Windows entry point and is never shipped. The output comparison ends before GPU drawing. The tests do not establish rendered appearance, actual traffic movement, all police behavior, UI wording or save persistence. The [community comparison](https://github.com/NotHGM/save-garage/issues/202) suggests that traffic yielding can differ on the base kit. See the [drive checklist](README.md#try-your-existing-valiant-first).

## Vodka 0.8.1

The installed launcher reports version 0.8.1. A separate local Rust test compiled the [native mod scanner](https://github.com/skuza-oss/vodka/blob/v0.8.1/launcher/src-tauri/src/mods.rs#L322-L371), [entry builder](https://github.com/skuza-oss/vodka/blob/v0.8.1/launcher/src-tauri/src/mods.rs#L420-L453) and [switch](https://github.com/skuza-oss/vodka/blob/v0.8.1/launcher/src-tauri/src/mods.rs#L787-L812) from the matching tag. It supplied only the installed default folder, with no optional extra folder or UI. A read-only scan returned one enabled `PoliceRegistration.dll` with neither a name conflict nor a shadowed entry. The switch ran only in a test copy and disabled and re-enabled this DLL while `viper_asi.dll` stayed enabled. The launcher window itself was unavailable for visual inspection.

## Reproduce the checks

Run from the PoliceRegistration source directory on this PC. The optional native checks use pefile 2024.8.26, Capstone 5.0.7 and Unicorn 2.1.4. The local research cache under `.build` contains `garagepolicevariants.py`, `vehicles.tsv`, `texts.tsv` and the isolated Unicorn dependency. The test reads the Valiant reference through its syntax tree.

```powershell
cargo fmt --check
cargo clippy --release --no-deps --locked --offline -- -D warnings
python verify/gameplay_checks.py -q
python verify/display_checks.py -q
python verify/traffic_checks.py -q
python verify/glass_checks.py -q
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\build.ps1
python verify/loader_check.py
```

The build produces `dist/SHA256SUMS.txt` covering the three physical DLLs. The loader test verifies the relative symlink separately. To roll back, close the game and use the saved `PoliceRegistration.dll` as the physical `mods/PoliceRegistration.dll`. Preserve any disabled suffix and the relative symlink. The game can persist changes made during play.

## Cross-checks

- [Kerosene vehicle mod slots](https://kerosene.gg/research/database/vehicle-mod-slots/) and the [vehicle item registry](https://github.com/shyncf-source/gta6-runtime-hashes/blob/main/data/items/vehicle_mods.tsv) provide reference names and IDs. The five material bindings and their effect were checked locally against this build.

- [Vodka source](https://github.com/skuza-oss/vodka/blob/v0.8.1/launcher/src-tauri/src/mods.rs#L787-L812) describes the per-file switch. The root plugin requires VIper to initialize its game callbacks.
- [ViceHook vehicle parts](https://github.com/0x000NULL/vicehook/blob/main/docs/research/vehicle-parts.md) covers the fit commands and expanded part lists. The mapping above comes from this installation's item definitions.

- [Kerosene's vehicle component reads](https://github.com/ACDevkit/Kerosene/blob/main/src/vehmods.cpp) and [shop logic](https://github.com/ACDevkit/Kerosene/blob/main/src/vehshop.cpp) document the fitted list and delayed updates. The pinned VIper wrapper labeled add maps to the removal command on this build. The recovery path uses the verified game add command directly.
- [GTA Town's Tempesta options](https://gtatown.com/garage/vehicles/pegassi-tempesta) and [the vehicle mod catalog](https://github.com/shyncf-source/gta6-runtime-hashes/blob/main/data/items/vehicle_mods.tsv) identify the front canards and splitters. Store entries and fitted items have different identifiers.
- [Scooter Bros name fields](https://github.com/NotHGM/save-garage/blob/main/engine/vehiclenames.py) and [the delivery script](https://github.com/Kieron-Austin/GTA6-Decompiled-Scripts/blob/65fc5aa9a23cd75c3e4c6b5c67b35124573bac13/prog5_08d17348.c#L1757438-L1757565) provided the nickname and serial cross-check.
- [VISE native mappings](https://github.com/letilav0/VISE/blob/main/profiles/natives.1.0.2.1.json) and [the VIper vehicle example](https://github.com/viper-mods/mod-vehicle-tracker-remover/blob/main/src/lib.rs) were checked against the installed gameplay handlers.
