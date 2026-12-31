"""Load the staged plugin with the matching offline VIper loader in a temporary child."""

import ctypes
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from stage_layout import PLUGIN, STAGE, VI_LINK

ROOT = Path(__file__).resolve().parents[1]
REQUIRED = (
    "Police Registration 1.0.0 | Pegassi Tempesta Valiant | Pay 'n' Spray | Euroform",
    "Valiant traffic lights=on listed=",
    "Valiant traffic end removed_request=",
    "phone=",
    "Valiant traffic lights on, not requested: ",
    "mission flag/script=",
    "Euroform approach",
    "Valiant Tempesta display queries installed",
    "registered Valiant spec=",
    "law_ok=",
    "taken, not registered",
    "police reaction stars=",
    "registered police vehicle, police interest cleared=",
    "base catalog body=",
    "shared equipment slots (item IDs)=",
    "after Euroform empty slot=",
    "pre-registration rim=",
    "rim snapshot zone=",
    "rim recovery readback=",
    "surface_ok=",
    "glass active (Valiant chassis, 5 stock links verified)",
    "glass complete=",
    "localized Valiant labels=",
    "program 9866AF61",
    "probe catalog source=",
    "automatic shop model=",
    "standard Tempesta registration target",
    "Tempesta registration item mismatch",
    "kit/tag/stars/pursuit",
)
OBSOLETE = (
    "flag67_restored=",
    "teleport_waypoint",
    "ENDZONE",
    "test_ownership",
    "Alt+T",
    "Press P again",
    "Pegassi Valiant",
    "Get out of the vehicle to teleport.",
    "Stolen flag cleared. Check garage and reload to verify ownership.",
    "Auto Pay n Spray + Valiant Euroform",
    "inspect_car",
    "prepare_shop",
    "tracker removal requested",
    "spawn_valiant",
    "fresh Tempesta",
    "Loading Valiant Tempesta",
    "Lose wanted level first.",
    "O twice for Pay n Spray.",
    "Wait for free roam with no wanted level.",
)


def child(enabled):
    mods = Path.cwd() / "mods"
    log = mods / "viper/logs/viper-core.log"
    log.unlink(missing_ok=True)
    roots = sorted(mods.glob("*.dll"))
    assert {p.name for p in roots} == ({"viper_asi.dll", PLUGIN} if enabled else {"viper_asi.dll"})
    # Match the runner's ordinary DLL discovery. The plugin itself has no
    # Windows entry point and only VIper runs its game initialization.
    loaded = [ctypes.WinDLL(str(dll)) for dll in roots]
    assert len(loaded) == len(roots)
    for _ in range(100):
        time.sleep(0.075)
        lines = log.read_text(errors="replace").splitlines() if log.exists() else ()
        mapped = [line for line in lines if ": mapped at" in line]
        empty = any("0 mods in " in line for line in lines)
        if mapped or empty:
            assert empty != enabled
            assert len(mapped) == int(enabled), lines
            if enabled:
                assert f"{VI_LINK.name}: mapped at" in mapped[0]
                assert "registers early" in mapped[0]
            print(
                f"Vodka switch {'on' if enabled else 'off'}: {len(mapped)} VIper mapping(s)",
                flush=True,
            )
            return
    raise RuntimeError(f"No VIper boot result in {log}")


def run():
    source = (ROOT / "src/lib.rs").read_text(encoding="utf-8")
    startup = source.split("m.on_start(", 1)[1].split("m.description(", 1)[0]
    assert "g.every(" in startup and "report(" not in startup and "notify(" not in startup
    link = STAGE / VI_LINK
    assert link.is_symlink() and link.samefile(STAGE / PLUGIN)
    assert not (STAGE / PLUGIN).is_symlink()
    assert not os.path.isabs(os.readlink(link))
    payload = (STAGE / PLUGIN).read_bytes()
    for message in REQUIRED:
        assert message.encode() in payload, f"Missing {message}"
    for message in OBSOLETE:
        assert message.encode() not in payload, f"Obsolete {message}"
    print("Release features, silent startup and removal of manual actions verified.", flush=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("VIPER_")}
    env["VIPER_OFFLINE"] = "1"
    with tempfile.TemporaryDirectory(prefix="valiant-test-", dir=ROOT / ".build") as test_dir:
        # Only the three staged files. Never pick up user mods, logs or saves.
        mods = Path(test_dir) / "mods"
        for rel in ("viper_asi.dll", "viper/core/viper_core.dll", PLUGIN):
            dest = mods / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(STAGE / rel, dest)
        view = mods / VI_LINK
        view.parent.mkdir(parents=True)
        view.symlink_to(os.readlink(link))
        current = mods / PLUGIN
        # Keep VIper's cache from earlier launches, just as on the user's PC.
        for suffix in ("", ".disabled", "", ".off", ""):
            selected = mods / (PLUGIN + suffix)
            if selected != current:
                current = current.rename(selected)
            assert view.exists() == (not suffix)
            subprocess.run(
                [
                    sys.executable,
                    str(Path(__file__).resolve()),
                    "--child",
                    "off" if suffix else "on",
                ],
                cwd=test_dir,
                check=True,
                env=env,
                timeout=20,
            )
    print("Isolated loader test passed. The game was not started.")


if __name__ == "__main__":
    if sys.argv[1:] in (["--child", "on"], ["--child", "off"]):
        child(sys.argv[2] == "on")
    else:
        run()
