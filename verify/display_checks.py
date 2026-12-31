"""Check the automatic entry points and the game's own localized labels."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "src"


class DisplayChecks(unittest.TestCase):
    def test_automatic_startup_and_cleanup(self):
        module = (SRC / "lib.rs").read_text(encoding="utf-8")
        self.assertIn("viper::register!(register);", module)
        registration = module.split("fn register(m: &mut Mod)", 1)[1]
        # VIper starts timers independently of keyboard actions. Only register
        # the automatic lifecycle and metadata, including in an empty config.
        self.assertCountEqual(
            re.findall(r"\bm\.(\w+)\s*\(", registration),
            ["on_start", "on_unload", "description"],
        )
        self.assertIn("g.every(250,", registration)
        self.assertIn("Ok(viper::Flow::Continue)", registration)
        self.assertEqual(
            re.findall(r"(\w+)::monitor\(g\)", registration),
            ["names", "theft", "shop_filter"],
        )
        self.assertEqual(
            re.findall(r"(\w+)::unload\(g\)", registration),
            ["glass", "shop_filter", "names"],
        )
        names = (SRC / "names.rs").read_text(encoding="utf-8")
        self.assertIn("registered::monitor(g, owned, now)", names)
        self.assertIn("traffic::monitor(g, owned, now)", names)

    def test_no_manual_commands_or_prompts(self):
        code = "\n".join(p.read_text(encoding="utf-8") for p in SRC.rglob("*.rs"))
        for token in (
            ".action(",
            "Key::",
            "Chord::",
            ".notify(",
            "teleport_waypoint",
            "test_ownership",
            "0x12C6863A44A5C057",
            "0x93A7DA1AAB7FF2C7",
        ):
            self.assertNotIn(token, code, token)
        for file in ("teleport.rs", "localized.rs", "messages.tsv"):
            self.assertFalse((SRC / file).exists(), file)

    def test_no_global_label_edits_or_abbreviation(self):
        code = "\n".join(p.read_text(encoding="utf-8") for p in SRC.rglob("*.rs"))
        for token in (".replace_text(", "HUD_LABEL", "variant_word", "Pegassi Valiant"):
            self.assertNotIn(token, code, token)

    def test_duplicated_variant_entries_are_distinct_from_the_make_and_base(self):
        data = (ROOT / ".build/texts.tsv").read_text(encoding="utf-8").splitlines()
        labels = dict(line.split("\t", 1) for line in data if "\t" in line)
        self.assertEqual(labels["57A501E7"], labels["F7377A50"])
        self.assertEqual(labels["30261540"], "Tempesta")
        self.assertEqual(labels["2045ABE8"], "Pegassi")
        self.assertEqual(labels["57A501E7"], "Tempesta valente")


if __name__ == "__main__":
    unittest.main()
