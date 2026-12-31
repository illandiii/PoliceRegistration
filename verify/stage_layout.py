"""Prepare only dist. Vodka toggles the physical file that VIper's link resolves to."""

import os
import shutil
import sys
from pathlib import Path

STAGE = Path(__file__).resolve().parents[1] / "dist/mods"
PLUGIN = "PoliceRegistration.dll"
VI_LINK = Path("viper/mods/police_registration.dll")


def build(dll):
    dest = STAGE / PLUGIN
    link = STAGE / VI_LINK
    for folder in (STAGE.parent, STAGE, link.parent.parent, link.parent):
        if folder.resolve() != folder:
            raise RuntimeError(f"Refusing a redirected staging directory {folder}")
    if dest.is_symlink() or any(Path(str(dest) + ext).exists() for ext in (".disabled", ".off")):
        raise RuntimeError(f"Unexpected staged target for {dest}")
    if dll.name != VI_LINK.name or not dll.is_file():
        raise RuntimeError(f"Expected a compiled VIper DLL, got {dll}")
    shutil.copyfile(dll, dest)
    target = os.path.relpath(dest, link.parent)
    if not link.is_symlink() or os.readlink(link) != target:
        # Replace the regular plugin staged by builds before 0.13. Never
        # follow an old link or write through it into the live mod directory.
        temp = link.with_suffix(".dll.staging")
        temp.symlink_to(target)
        try:
            os.replace(temp, link)
        finally:
            temp.unlink(missing_ok=True)
    if not link.is_symlink() or not link.samefile(dest):
        raise RuntimeError("VIper must resolve the DLL toggled by Vodka")


if __name__ == "__main__":
    build(Path(sys.argv[1]))
