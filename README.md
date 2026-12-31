# Police Registration (v1.0.0)

Own, register, and customize police vehicles in **GTA VI Story Mode (build 1.0.2.1)** — with full **Pegassi Tempesta Valiant** Euroform customization, working window tints, wheel & equipment recovery, localized naming, emergency-lights traffic yielding, and realistic police theft reactions.

![Police Registration v1.0.0](docs/images/cover.jpg)

> **Tested on:** GTA VI **1.0.2.1** (offline Story Mode only — NOT for Online), **Vodka 0.8.1 / 0.9.0**, **VIper 0.3.12** (included unmodified in the release ZIP). Requires neither VISE nor ViceHook.
> **Always use a separate manual save** before installing or testing vehicle mods.

## Features

- **100% Automatic & Silent:** Zero hotkeys, no startup popups, no menu clutter.
- **Pay 'n' Spray Police Registration:** Drive supported police vehicles into any of the 19 Pay 'n' Sprays to register and insure them through the game's own pricing & payment system (e.g., $38,750 quote for the Pegassi Tempesta Valiant).
- **Euroform Customization for Pegassi Tempesta Valiant:** Switches a verified registered Valiant onto the standard Tempesta kit while preserving the police livery, roof lightbar, siren, wheels, and chassis — unlocking hoods, canards, splitters, diffusers, skirts, exhausts, spoilers, tow hook, roll cage, and performance upgrades.
- **Working Window Tints:** Restores the five civilian Tempesta window glass bindings on the Valiant chassis so all 28 tint combinations (including Limo, Blue, Cyan, and separate front/rear tints) render properly while keeping the police chassis and lightbar intact.
- **Wheel & Equipment Recovery:** Protects and automatically recovers factory Floszen rims, tyres, surface layouts (including Color fill), livery, lighting, and siren equipment if a shop rebuild clears occupied slots.
- **Proper Localized Naming:** Keeps **Pegassi** (make) and **Tempesta Valiant** (model) cleanly separated across HUD and Scooter Bros in the game's active language, while preserving custom player nicknames.
- **Working Emergency-Lights Traffic Yielding:** Nearby drivers on the same road (within ~150 m with room to pull over) yield when your registered Valiant's emergency lights are on — in both free roam and missions.
- **Realistic Police Theft Reaction:** Driving your legitimately registered police car past officers will not trigger a wanted level. Stealing an *unregistered* police car, bike, boat, or helicopter outside missions triggers a 2-star response once per stolen vehicle (even without a witness), which fades normally when you evade pursuit.

## Installation

1. **Close GTA VI and Vodka completely.**
2. Download **[`PoliceRegistration-v1.0.0.zip`](https://github.com/illandiii/PoliceRegistration/releases/download/v1.0.0/PoliceRegistration-v1.0.0.zip)** from [Releases](https://github.com/illandiii/PoliceRegistration/releases/tag/v1.0.0).
3. Extract its contents directly into Vodka's `app\mods\` folder so you have:
   - `mods\viper_asi.dll`
   - `mods\viper\core\viper_core.dll`
   - `mods\viper\mods\police_registration.dll`
   *(If you already have VIper 0.3.12+ installed, you only need to copy `viper\mods\police_registration.dll` into your existing `mods\viper\mods\` folder.)*
4. Open **Vodka**, make sure **`viper_asi.dll`** is enabled in MODS, and launch Story Mode.

### Uninstallation
1. Close GTA VI and Vodka.
2. Delete `mods\viper\mods\police_registration.dll` (and `mods\viper_asi.dll` + `mods\viper\` if no other VIper mod is installed).
3. Original GTA VI files are never modified.

## Building From Source

Want to inspect the Rust source and compile `police_registration.dll` yourself?

1. Install Rust (Windows x64 MSVC toolchain), Visual Studio Build Tools (C++), Git, and Python 3.
2. Run from this repository root in PowerShell:
   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\build.ps1
   ```
   *(Pass `-GameExe ""` to skip checking against a local `game_scarlett_master.exe` header.)*
3. All Rust policy tests (33) and simulated gameplay tests (53) run automatically before packaging into `dist\`.

## Verification & Technical Notes

See [`VALIANT_VERIFICATION.md`](VALIANT_VERIFICATION.md) for the complete technical verification report covering shop hooks, window glass bindings, wheel recovery, police reactions, and traffic yielding.

## Credits & Licences

- Licensed under **[GPL-3.0-or-later](LICENSE)**.
- See [`CREDITS.md`](CREDITS.md) and [`registry/Kerosene-LICENSE.txt`](registry/Kerosene-LICENSE.txt) for all upstream credits (VIper 0.3.12, Kerosene MIT data, Vodka, ViceHook, VISE, Save Garage, GTA6-Decompiled-Scripts) and AI disclosure.
