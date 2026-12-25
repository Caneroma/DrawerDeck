"""Tests for the picture library: the generator that reads the downloaded Phosphor
source, the data file it writes, and the font and table that scripts/gen-icon-font.py
makes from that data.

Run from the repository root:

    python3 -m unittest discover -s scripts/tests -t scripts/tests
"""

import importlib.util
import io
import pathlib
import re
import unittest

from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent


def load(name, relative):
    spec = importlib.util.spec_from_file_location(name, ROOT / relative)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lib = load("gen_icon_library", "scripts/gen-icon-library.py")
font = load("gen_icon_font", "scripts/gen-icon-font.py")

GOOD = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="currentColor">'
PICTURE_RS = ROOT / "crates/desktop/src/macros/picture.rs"


def library():
    return lib.read_library(lib.LIBRARY_PATH)


def offered_names():
    text = PICTURE_RS.read_text(encoding="utf-8")
    block = text.split("pub const PICTURES: [&str; 51] = [", 1)[1].split("];", 1)[0]
    return re.findall(r'"([a-z0-9-]+)"', block)


class ParsingSourceFiles(unittest.TestCase):
    def test_a_plain_path_is_accepted(self):
        text = GOOD + '<path d="M0,0H256V256Z"/></svg>'
        self.assertEqual(lib.parse_icon_svg(text), ["M0,0H256V256Z"])

    def test_several_paths_keep_their_order(self):
        text = GOOD + '<path d="M0,0Z"/><path d="M1,1Z"/></svg>'
        self.assertEqual(lib.parse_icon_svg(text), ["M0,0Z", "M1,1Z"])

    def test_anything_but_path_elements_is_refused(self):
        refused = [
            GOOD + '<script>alert(1)</script></svg>',
            GOOD + '<rect width="256" height="256"/></svg>',
            GOOD + '<circle cx="1" cy="1" r="1"/></svg>',
            GOOD + '<path d="M0,0Z"/><text>x</text></svg>',
            GOOD + '<g><path d="M0,0Z"/></g></svg>',
        ]
        for text in refused:
            with self.subTest(text=text[-40:]):
                with self.assertRaises(SystemExit):
                    lib.parse_icon_svg(text)

    def test_an_attribute_other_than_d_is_refused(self):
        refused = [
            GOOD + '<path d="M0,0Z" onload="x()"/></svg>',
            GOOD + '<path d="M0,0Z" style="fill:red"/></svg>',
            GOOD + '<path d="M0,0Z" transform="rotate(1)"/></svg>',
        ]
        for text in refused:
            with self.subTest(text=text[-40:]):
                with self.assertRaises(SystemExit):
                    lib.parse_icon_svg(text)

    def test_path_data_takes_only_path_characters(self):
        refused = [
            GOOD + '<path d="M0,0<script>Z"/></svg>',
            GOOD + '<path d="M0,0 javascript:Z"/></svg>',
            GOOD + '<path d="M0,0&amp;Z"/></svg>',
            GOOD + '<path d="M0,0\'Z"/></svg>',
            GOOD + '<path d=""/></svg>',
        ]
        for text in refused:
            with self.subTest(text=text[-40:]):
                with self.assertRaises(SystemExit):
                    lib.parse_icon_svg(text)

    def test_text_outside_the_svg_is_refused(self):
        with self.assertRaises(SystemExit):
            lib.parse_icon_svg(GOOD + '<path d="M0,0Z"/></svg><script>x</script>')
        with self.assertRaises(SystemExit):
            lib.parse_icon_svg('<!-- x -->' + GOOD + '<path d="M0,0Z"/></svg>')

    def test_a_wrong_root_is_refused(self):
        with self.assertRaises(SystemExit):
            lib.parse_icon_svg('<svg viewBox="0 0 24 24"><path d="M0,0Z"/></svg>')

    def test_a_name_or_tag_word_with_quotes_or_backslashes_is_refused(self):
        with self.assertRaises(SystemExit):
            lib.check_word('bad"word')
        with self.assertRaises(SystemExit):
            lib.check_word('bad\\word')
        with self.assertRaises(SystemExit):
            lib.check_name('Not-Lower')
        lib.check_word("technology & development")
        lib.check_name("arrow-counter-clockwise")


class TheDataFile(unittest.TestCase):
    def test_it_holds_the_whole_phosphor_set_of_1512_names(self):
        data = library()
        self.assertEqual(data["version"], "2.1.1")
        self.assertEqual(len(data["icons"]), 1512)

    def test_names_are_sorted_and_unique(self):
        names = [icon["name"] for icon in library()["icons"]]
        self.assertEqual(names, sorted(names))
        self.assertEqual(len(set(names)), len(names))

    def test_every_name_has_a_filled_and_an_outline_picture_of_path_data_only(self):
        for icon in library()["icons"]:
            with self.subTest(name=icon["name"]):
                self.assertTrue(icon["fill"], "no filled path")
                self.assertTrue(icon["outline"], "no outline path")
                for d in icon["fill"] + icon["outline"]:
                    self.assertRegex(d, lib.PATH_DATA)

    def test_the_licence_and_version_sit_beside_it(self):
        self.assertTrue((lib.LIBRARY_PATH.parent / "LICENSE-phosphor.txt").exists())
        self.assertIn("MIT License", (lib.LIBRARY_PATH.parent / "LICENSE-phosphor.txt").read_text())

    def test_the_fifty_one_offered_names_are_all_in_the_library(self):
        names = {icon["name"] for icon in library()["icons"]}
        for name in offered_names():
            self.assertIn(name, names)

    def test_the_fifteen_redrawn_names_keep_the_drawing_of_the_page_set(self):
        page = lib.page_set_paths()
        data = {icon["name"]: icon for icon in library()["icons"]}
        for key, paths in page.items():
            name = key[:-2] if key.endswith(":o") else key
            icon = data[name]
            want = icon["outline"] if key.endswith(":o") else icon["fill"]
            self.assertEqual(want, paths, key)

    def test_the_outline_names_drawn_in_the_font_are_the_ones_the_window_uses_today(self):
        data = library()
        names = {icon["name"] for icon in data["icons"]}
        self.assertGreaterEqual(len(data["outlines_in_font"]), 40)
        for key in data["outlines_in_font"]:
            self.assertTrue(key.endswith(":o"), key)
            self.assertIn(key[:-2], names)
        self.assertIn("article:o", data["outlines_in_font"])


class TheFontAndTable(unittest.TestCase):
    def test_every_fill_name_and_every_font_outline_has_a_character(self):
        data = font.load_library()
        names = font.font_names(data)
        self.assertEqual(len(names), 1512 + len(data["outlines_in_font"]))
        self.assertEqual(names, sorted(names))
        for name in names:
            self.assertIsNotNone(font.glyph_char(names, name), name)

    def test_the_font_draws_every_name_and_the_table_lists_every_filled_name(self):
        data = font.load_library()
        names = font.font_names(data)
        blob = font.build_font(names, data)
        cmap = TTFont(io.BytesIO(blob)).getBestCmap()
        for index, name in enumerate(names):
            self.assertEqual(cmap[0xE000 + index], font.glyph_name(0xE000 + index), name)
        text = font.rust_source(names, data)
        for row in data["icons"]:
            self.assertIn(f'("{row[0]}", ', text)

    def test_a_multi_path_picture_is_one_glyph_with_all_its_contours(self):
        data = font.load_library()
        stack = next(row for row in data["icons"] if row[0] == "stack")
        self.assertGreater(len(stack[1]), 1)
        glyph = font.glyph_for(stack[1])
        glyph.recalcBounds(None)
        self.assertGreaterEqual(glyph.numberOfContours, 2)

    def test_the_checker_passes_on_the_committed_files(self):
        self.assertEqual(font.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
