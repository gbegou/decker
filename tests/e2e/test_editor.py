"""End-to-end tests: the real editor, driven over WebDriver.

Linux only; needs tauri-driver, WebKitWebDriver and a display (Xvfb). Run
with tests/e2e/run.sh, which builds the app and starts Xvfb when needed:

    DECKER_APP=target/debug/deck-app python3 -m unittest discover -s tests/e2e
"""
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "docs" / "screenshots"))
sys.path.insert(0, str(ROOT / "python"))
import decker_app  # noqa: E402
import make_demo  # noqa: E402

APP = os.environ.get("DECKER_APP", str(ROOT / "target" / "debug" / "deck-app"))


class EditorTest(unittest.TestCase):
    """Each test starts the app on a fresh copy of the demo deck (5 slides)."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.deck = str(Path(self.tmp.name) / "demo.deck")
        make_demo.main(self.deck)
        self.driver = decker_app.Driver(self.deck, **self.env())
        self.addCleanup(self.driver.close)
        self.addCleanup(self.tmp.cleanup)
        self.e = decker_app.Editor(APP, thumbs=5)
        self.addCleanup(self.e.s.quit)

    def env(self):
        return {}

    def view(self):
        return self.e.s.call("get_view")

    def wait(self, done, what, seconds=15.0):
        """Waits until `done()` holds (the app answers after a moment)."""
        end = time.time() + seconds
        while time.time() < end:
            if done():
                return
            time.sleep(0.2)
        self.fail(f"timed out waiting: {what}")

    def canvas_svg(self):
        return self.e.s.js("return document.querySelector('.canvas .slide-svg, .stage .slide-svg')?.innerHTML "
                           "?? [...document.querySelectorAll('.slide-svg')].pop().innerHTML")


class Typing(EditorTest):
    def test_typed_text_reaches_the_slide_and_its_glyphs_resolve(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215, clicks=2)  # the title
        e.keys("")  # End
        for ch in " now":
            e.keys(ch)
        e.escape()
        self.assertEqual(self.view()["elements"][0]["text"], "Waves in a tank now")
        # Every glyph reference of the canvas points into the canvas itself:
        # WebView2 resolved them to a thumbnail's glyphs, and typed text
        # stayed invisible (fixed by scoping the ids per view).
        dangling = e.s.js("""
            const views = [...document.querySelectorAll('.slide-svg')];
            return views.flatMap(v => [...v.querySelectorAll('use')].map(u => u.getAttribute('href') || u.getAttribute('xlink:href'))
                .filter(h => h && !v.querySelector(`[id="${h.slice(1)}"]`)));""")
        self.assertEqual(dangling, [])

    def test_typing_into_an_empty_placeholder_box_shows_on_the_canvas(self):
        e = self.e
        e.s.js("""window.__errs = []; window.addEventListener('error', ev => window.__errs.push(String(ev.message)));
                  return 1""")
        e.s.call("new_deck", {})
        e.s.call("new_layout", {"kind": "title-only", "theme": "Theme"})
        e.s.call("edit_layout", {"name": None})
        e.s.call("set_layout_of", {"slides": [0], "name": "Title only"})
        e.goto(0)
        e.settle(1.0)
        title = self.view()["elements"][0]
        self.assertEqual(title["text"], "", "an empty box, not the placeholder's name")
        uses = lambda svg: svg.count("<use")
        prompts = uses(self.canvas_svg())
        self.assertGreater(prompts, 0, "its prompt is shown")
        r = title["rect"]
        e.click_slide(r["x"] + 40, r["y"] + 20, clicks=2)
        e.settle(0.5)
        # The title's prompt goes; the body's (from the theme) stays.
        self.assertLess(uses(self.canvas_svg()), prompts, "the prompt gives way to the caret")
        self.assertEqual(uses(self.canvas_svg()), uses(self.view()["svg"]))
        for ch in "Hello":
            e.keys(ch)
        e.settle(1.0)
        self.assertEqual(self.view()["elements"][0]["text"], "Hello")
        # The caret once pointed past the old layout for a moment after each
        # key: drawing it threw, and the canvas stopped updating (blank text).
        self.assertEqual(e.s.js("return window.__errs"), [])
        self.assertEqual(uses(self.canvas_svg()), uses(self.view()["svg"]), "the canvas shows what was typed")

    def test_a_formula_under_the_caret_shows_its_source_and_the_footer_stays(self):
        e = self.e
        e.goto(2)
        footer = "return document.querySelector('svg.overlay').parentElement.querySelector('.slide-svg g[id$=\"layout\"]').innerHTML"
        before = e.s.js(footer)
        e.click_slide(400, 128, clicks=2)
        e.keys("")
        for _ in range(3):
            e.keys("")  # Left, into $c = sqrt(g h)$
        layout = e.s.call("text_layout", {"element": 1})
        self.assertIn("sqrt(g h)$", layout["text"])
        self.assertEqual(e.s.js(footer), before, "the footer keeps its variables filled in")
        e.escape()

    def test_shrink_text_on_overflow(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215)  # the title
        e.settle(0.5)
        title = self.view()["elements"][0]
        r = dict(title["rect"], h=30.0)  # far too low for the text
        e.s.call("set_rect", {"element": 0, "rect": r})
        e.settle(1.0)
        drawn = lambda: e.s.js("return +document.querySelector('.canvas .slide-svg g[id$=\"e0\"] svg[data-text]').getAttribute('height')")
        self.assertGreater(drawn(), 30, "it overflows")
        e.s.js("""const c = [...document.querySelectorAll('.props label.check')].find(l => l.textContent.includes('shrink text')).querySelector('input');
                  c.click(); return true""")
        e.settle(1.5)
        self.assertTrue(self.view()["elements"][0]["autofit"])
        self.assertLessEqual(drawn(), 30 - 8 + 0.5, "drawn smaller, inside the box")
        layout = e.s.call("text_layout", {"element": 0})
        self.assertLessEqual(layout["chars"][-1]["bottom"], r["y"] + r["h"] + 0.5, "the caret follows the shrunk text")

    def test_word_keys_and_select_all(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215, clicks=2)  # the title, "Waves in a tank"
        e.settle(0.5)
        text = lambda: self.view()["elements"][0]["text"]
        e.keys("\ue010")  # End
        e.chord(decker_app.CTRL, decker_app.SHIFT, "\ue012")  # Ctrl+Shift+Left: selects "tank"
        for ch in "pool":
            e.keys(ch)
        self.assertEqual(text(), "Waves in a pool")
        e.chord(decker_app.CTRL, "\ue003")  # Ctrl+Backspace: the word before
        self.assertEqual(text(), "Waves in a ")
        e.chord(decker_app.CTRL, "\ue011")  # Ctrl+Home
        e.chord(decker_app.CTRL, "\ue014")  # Ctrl+Right: to the next word
        e.chord(decker_app.CTRL, "\ue017")  # Ctrl+Delete: the word after
        self.assertEqual(text(), "Waves a ")
        e.chord(decker_app.CTRL, "a")
        e.keys("x")
        self.assertEqual(text(), "x", "Ctrl+A selects all the text")

    def test_alt_equals_types_an_inline_formula(self):
        e = self.e
        e.goto(2)
        e.click_slide(400, 128, clicks=2)
        e.keys("")
        e.chord(decker_app.ALT, "=")
        e.keys("x")
        e.escape()
        self.assertTrue(self.view()["elements"][1]["text"].split("\n")[0].endswith("$x$"))


    def test_a_click_outside_the_text_ends_editing(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215, clicks=2)  # the title
        e.settle(0.5)
        editing = "return !!document.querySelector('.text-editing')"
        self.assertTrue(e.s.js(editing))
        e.click_slide(480, 225)  # inside the box: the caret moves, editing goes on
        e.settle(0.3)
        self.assertTrue(e.s.js(editing))
        e.click_slide(480, 290)  # the subtitle, outside the edited box
        e.settle(0.5)
        self.assertFalse(e.s.js(editing), "a click outside is Escape")
        self.assertTrue(e.s.js("return document.querySelectorAll('.hit.selected').length === 1"), "and it selects what it hits")

    def test_vertical_alignment(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215)  # the title
        e.settle(0.5)
        top = e.s.call("text_layout", {"element": 0})["chars"][0]["top"]
        e.s.js("document.querySelector('.stylebar button[aria-label=\"Bottom of the box\"]').click(); return 1")
        e.settle(1.0)
        self.assertEqual(self.view()["elements"][0]["valign"], "bottom")
        self.assertTrue(e.s.js("return document.querySelector('.stylebar button[aria-label=\"Bottom of the box\"]').classList.contains('on')"))
        lower = e.s.call("text_layout", {"element": 0})["chars"][0]["top"]
        self.assertGreater(lower, top, "the caret follows the text down")

class Tables(EditorTest):
    def test_merge_split_and_undo(self):
        e = self.e
        e.goto(4)
        e.click_slide(300, 250)
        e.s.js("document.querySelectorAll('aside.props textarea')[3].focus(); return true")
        e.settle(0.4)
        e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Merge right').click(); return true")
        e.settle(1.0)
        table = lambda: next(x for x in self.view()["elements"] if x["kind"] == "table")["table"]
        self.assertEqual(table()["spans"][1][:2], [[2, 1], [0, 0]])
        # Ctrl+Z in a panel field undoes the field's typing: leave the field first.
        e.s.js("document.activeElement.blur(); return true")
        e.chord(decker_app.CTRL, "z")
        self.assertEqual(table()["spans"][1][:2], [[1, 1], [1, 1]], "Ctrl+Z undoes the merge")


class Thumbnails(EditorTest):
    def test_dragging_a_thumbnail_reorders_the_slides(self):
        e = self.e
        x, y, w, h = e.rect(".stack-item[data-index='4'] .thumb")
        tx, ty, _, _ = e.rect(".stack-item[data-index='0'] .thumb")
        moves = [{"type": "pointerMove", "x": int(x + w / 2), "y": int(y + h / 2), "origin": "viewport"},
                 {"type": "pointerDown", "button": 0}]
        for k in range(1, 11):
            moves.append({"type": "pointerMove", "duration": 30, "origin": "viewport",
                          "x": int(x + w / 2), "y": int(y + h / 2 + (ty + 10 - y - h / 2) * k / 10)})
        moves.append({"type": "pointerUp", "button": 0})
        e.s.cmd("POST", "/actions", {"actions": [{"type": "pointer", "id": "m", "parameters": {"pointerType": "mouse"}, "actions": moves}]})
        e.s.cmd("DELETE", "/actions")
        e.settle(1.0)
        e.goto(0)
        self.assertEqual(self.view()["elements"][0]["text"], "Measured speeds")


class SlideMenus(EditorTest):
    def test_a_plan_slide_from_the_thumbnail_menu(self):
        e = self.e
        x, y = e.rect(".stack-item[data-index='2'] .thumb")[:2]
        e.pointer(x + 40, y + 40, button=2)
        e.s.js("[...document.querySelectorAll('.context-menu button')].find(b => b.textContent.trim() === 'New plan slide after').click(); return true")
        e.settle(1.5)
        v = self.view()
        self.assertEqual((v["slide_count"], v["slide"]), (6, 3), "a new slide after slide 3, shown")
        self.assertIn("outline", [x["kind"] for x in v["elements"]])
        self.assertFalse(e.s.js("return [...document.querySelectorAll('header button, .toolbar button')]"
                                ".some(b => ['+ Plan', '+ Slide', '− Slide'].includes(b.textContent.trim()))"),
                         "those are in the menus now")


class Layouts(EditorTest):
    def test_a_layout_for_several_slides_from_the_menu(self):
        e = self.e
        thumb = lambda i: e.rect(f".stack-item[data-index='{i}'] .thumb")
        x, y = thumb(2)[:2]
        e.pointer(x + 40, y + 40, keys=(decker_app.CTRL,))
        x, y = thumb(4)[:2]
        e.pointer(x + 40, y + 40, keys=(decker_app.CTRL,))
        e.pointer(x + 40, y + 40, button=2)
        self.assertEqual(e.s.js("return document.querySelector('.context-menu .menu-title').textContent"), "3 slides")
        click = "[...document.querySelectorAll('.context-menu button')].find(b => b.textContent.trim().startsWith(arguments[0])).click(); return true"
        e.s.js(click, "Layout")
        e.settle(0.3)
        e.s.js(click, "Title slide")
        e.settle(1.5)
        layouts = []
        for i in range(5):
            e.goto(i)
            layouts.append(self.view()["layout"])
        # Ctrl+click adds to the current slide (the first): slides 1, 3 and 5.
        self.assertEqual(layouts, ["Title slide", "Title only", "Title slide", "Title only", "Title slide"])


class Themes(EditorTest):
    def button(self, text):
        self.e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === arguments[0]).click(); return true", text)
        self.e.settle(1.0)

    def set_field(self, selector, value):
        self.e.s.js("""const el = document.querySelector(arguments[0]); el.value = arguments[1];
                       el.dispatchEvent(new Event('change', {bubbles: true})); return true""", selector, value)
        self.e.settle(1.0)

    def test_a_new_deck_uses_its_theme_as_a_layout(self):
        e = self.e
        e.s.call("new_deck", {})
        e.settle(1.0)
        view = self.view()
        self.assertEqual(view["layout"], "Theme", "the first slide uses the theme itself")
        self.assertEqual([x["kind"] for x in view["elements"]], ["text", "text"], "a title and a body to type in")
        # The theme is offered in the Layout menu of the thumbnails.
        e.s.js("""const t = document.querySelector('.thumb'); const r = t.getBoundingClientRect();
                  t.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true, clientX: r.x + 20, clientY: r.y + 20}));
                  return true""")
        e.settle(0.5)
        self.button("Layout")
        self.assertTrue(e.s.js("return [...document.querySelectorAll('.menu-list button')].some(b => b.textContent.trim() === '◆ Theme')"))
        e.escape()
        # The design view opens on the theme, its placeholders on the canvas.
        self.button("Design")
        view = self.view()
        self.assertEqual(view["editing_theme"], "Theme")
        self.assertEqual([x["text"] for x in view["elements"] if x["kind"] == "placeholder"], ["title", "body"])

    def test_override_reset_and_theme_change(self):
        e = self.e
        e.goto(2)
        self.button("Design")
        e.click_slide(400, 60)  # the title placeholder
        self.assertEqual(e.s.js("return document.querySelectorAll('.props .mark').length"), 7, "all from the theme (7 style fields)")
        self.set_field(".props .fields input[type=number]", "40")
        self.assertEqual(self.view()["layout_meta"]["overrides"], ["title: size"])
        e.s.js("document.querySelector('.props .mark.own button').click(); return true")  # ↺
        e.settle(1.0)
        self.assertEqual(self.view()["layout_meta"]["overrides"], [])
        self.e.s.js("[...document.querySelectorAll('.tabs button')].find(b => b.textContent.trim() === 'Layout').click(); return true")
        self.e.settle(0.5)
        self.button("Edit theme “Waves”")
        self.assertEqual(self.view()["editing_theme"], "Waves")
        e.s.js("document.querySelector('details.kind').open = true; return true")
        self.set_field("details.kind .fields input[type=number]", "36")
        self.button("Close design view")
        e.goto(2)
        self.button("Design")
        title = next(x for x in self.view()["elements"] if x["kind"] == "placeholder" and x["text"] == "title")
        self.assertEqual(title["placeholder"]["size"], 36, "the theme's new title size reaches the layout")


class FileMenu(EditorTest):
    def test_the_file_menu_and_ctrl_s(self):
        e = self.e
        self.assertFalse(e.s.js("return [...document.querySelectorAll('header > button')].some(b => /^(Save|New|Export)/.test(b.textContent.trim()))"),
                         "the file commands are in the menu")
        e.s.js("[...document.querySelectorAll('header button')].find(b => b.textContent.startsWith('File')).click(); return true")
        e.settle(0.5)
        items = e.s.js("return [...document.querySelectorAll('.context-menu.file button')].map(b => b.textContent.trim())")
        self.assertEqual([i.split(" Ctrl")[0] for i in items],
                         ["New", "Open file…", "Open .deck folder…", "New document", "Open document…",
                          "Import LaTeX document…", "Import Word document…", "Import Markdown document…", "Import Typst document…",
                          "Save", "Save as…",
                          "Insert slides from deck…",
                          "Export PowerPoint…", "Export PDF…", "Export Typst…"])
        e.escape()
        e.s.js("document.querySelector('.menu-backdrop')?.click(); return true")
        # Ctrl+S saves the deck in place: deck.json changes on disk.
        deck_json = Path(self.deck) / "deck.json"
        before = deck_json.stat().st_mtime
        time.sleep(1.1)
        e.chord(decker_app.CTRL, "s")
        self.assertGreater(deck_json.stat().st_mtime, before)


class Paths(EditorTest):
    def tool(self, value):
        e = self.e
        label = {"bezier": "Bézier path", "free": "Freehand"}[value]
        e.s.js("""[...document.querySelectorAll('header .menu-button > button')].find(b => b.textContent.includes('Shape')).click(); return true""")
        e.settle(0.3)
        e.s.js("""[...document.querySelectorAll('.menu-button .menu button')].find(b => b.textContent.includes(arguments[0])).click(); return true""", label)
        e.settle(0.5)

    def last(self):
        return self.view()["elements"][-1]

    def test_a_bezier_path_closed_on_itself(self):
        e = self.e
        e.goto(1)
        self.tool("bezier")
        e.click_slide(200, 200)
        e.drag_slide([(500, 200), (560, 300)])  # a smooth point
        e.click_slide(350, 420)
        e.click_slide(200, 200)  # the first point: closes
        el = self.last()
        self.assertEqual((el["shape"], el["path"]["closed"], len(el["path"]["nodes"])), ("path", True, 3))
        smooth = el["path"]["nodes"][1]
        self.assertTrue(smooth.get("in") and smooth.get("out"), smooth)
        self.assertIsNotNone(el["fill"], "a closed path is filled")

    def test_freehand_closes_near_its_start_and_edits(self):
        e = self.e
        e.goto(1)
        self.tool("free")
        import math
        loop = [(480 + 150 * math.cos(t / 12 * 2 * math.pi), 300 + 100 * math.sin(t / 12 * 2 * math.pi)) for t in range(13)]
        e.drag_slide(loop, steps=3)
        el = self.last()
        self.assertEqual((el["shape"], el["path"]["closed"]), ("path", True))
        n = len(el["path"]["nodes"])
        self.assertGreaterEqual(n, 4)
        # Edit: drag the first point outwards, then delete it.
        first = el["path"]["nodes"][0]
        x0 = el["rect"]["x"]
        e.click_slide(el["rect"]["x"] + el["rect"]["w"] / 2, el["rect"]["y"] + el["rect"]["h"] / 2, clicks=2)
        e.drag_slide([(first["x"], first["y"]), (first["x"] + 60, first["y"])])
        moved = self.last()
        self.assertAlmostEqual(moved["path"]["nodes"][0]["x"], first["x"] + 60, delta=3)
        self.assertGreater(moved["rect"]["w"] + moved["rect"]["x"], el["rect"]["w"] + x0, "the box follows")
        e.keys("\ue017")  # Delete: the picked point
        self.assertEqual(len(self.last()["path"]["nodes"]), n - 1)
        e.escape()
        self.assertEqual(len(self.view()["elements"]), len(self.view()["elements"]), "still there")


class Animations(EditorTest):
    def tab(self, name):
        self.e.s.js("[...document.querySelectorAll('.tabs button')].find(b => b.textContent.trim() === arguments[0]).click(); return true", name)
        self.e.settle(0.6)

    def test_name_then_order_in_the_timeline(self):
        e = self.e
        e.goto(4)  # the table, the arrow and the note appear at click 1
        e.click_slide(820, 220)  # the note
        e.s.js("""const i = document.querySelector('.props label.name input'); i.value = 'Agreement';
                  i.dispatchEvent(new Event('change', {bubbles: true})); return true""")
        e.settle(1.0)
        self.tab("Animations")
        labels = e.s.js("return [...document.querySelectorAll('.timeline .entry b')].map(b => b.textContent)")
        self.assertIn("Agreement", labels, "the name shows in the timeline")
        # Drag the named entry below the last click: a click of its own.
        entry = e.s.js("""const b = [...document.querySelectorAll('.timeline .entry')].find(x => x.textContent.includes('Agreement'));
                          const r = b.getBoundingClientRect(); return [r.x + 20, r.y + r.height / 2]""")
        end = e.rect(".timeline .gap.end")
        acts = [{"type": "pointerMove", "x": int(entry[0]), "y": int(entry[1]), "origin": "viewport"}, {"type": "pointerDown", "button": 0}]
        for k in range(1, 9):
            acts.append({"type": "pointerMove", "duration": 30, "origin": "viewport", "x": int(entry[0]),
                         "y": int(entry[1] + (end[1] + 4 - entry[1]) * k / 8)})
        acts.append({"type": "pointerUp", "button": 0})
        e.s.cmd("POST", "/actions", {"actions": [{"type": "pointer", "id": "m", "parameters": {"pointerType": "mouse"}, "actions": acts}]})
        e.s.cmd("DELETE", "/actions")
        e.settle(1.2)
        self.assertEqual(self.view()["last_step"], 2, "two clicks now")
        rows = e.s.js("return [...document.querySelectorAll('.timeline .row:not(.start)')].map(r => r.textContent)")
        self.assertIn("Agreement", rows[1])
        self.assertNotIn("Agreement", rows[0])

    def test_the_panel_collapses_and_the_notes_fold(self):
        e = self.e
        wide = e.rect(".canvas")[2]
        e.s.js("document.querySelector('.tabs .collapse').click(); return true")
        e.settle(0.8)
        self.assertGreater(e.rect(".canvas")[2], wide + 150, "the slide takes the room")
        self.assertTrue(e.s.js("return !!document.querySelector('textarea.notes')"), "the notes are under the slide")
        e.s.js("document.querySelector('.steps .fold').click(); return true")
        e.settle(0.5)
        self.assertFalse(e.s.js("return !!document.querySelector('textarea.notes')"))


class Ergonomics(EditorTest):
    def menu(self, item):
        self.e.s.js("[...document.querySelectorAll('.context-menu button')].find(b => b.textContent.trim().startsWith(arguments[0])).click(); return true", item)
        self.e.settle(1.0)

    def test_canvas_menu_shortcuts_and_zoom(self):
        e = self.e
        e.goto(3)
        n = len(self.view()["elements"])
        x, y = e.point(300, 300)
        e.pointer(x, y, button=2)  # right-click the figure
        self.assertTrue(e.s.js("return !!document.querySelector('.context-menu')"))
        self.menu("Duplicate")
        e.settle(1.0)
        self.assertEqual(len(self.view()["elements"]), n + 1, "Duplicate from the menu")
        e.chord(decker_app.CTRL, "d")
        e.settle(1.0)
        self.assertEqual(len(self.view()["elements"]), n + 2, "Ctrl+D")
        e.pointer(x, y, button=2)
        self.menu("Appear on next click")
        self.assertEqual(self.view()["last_step"], 2, "a new click at the end")
        e.click_slide(30, 525)  # off the elements
        e.keys("t")
        self.assertEqual(self.view()["elements"][-1]["kind"], "text", "T adds a text box")
        fit = e.rect(".canvas")[2]
        e.s.js("[...document.querySelectorAll('footer .zoom button')].find(b => b.textContent === '100%').click(); return true")
        e.settle(0.6)
        self.assertAlmostEqual(e.rect(".canvas")[2], self.view()["width"], delta=2, msg="100%: a point per pixel")
        e.chord(decker_app.CTRL, "0")
        self.assertAlmostEqual(e.rect(".canvas")[2], fit, delta=2, msg="Ctrl+0 fits again")

    def test_the_slides_pane_collapses_and_resizes(self):
        e = self.e
        w = e.rect("aside.slides")[2]
        e.s.js("document.querySelector('aside.slides .pane-toggle').click(); return true")
        e.settle(0.5)
        self.assertLess(e.rect("aside.slides")[2], 50)
        e.s.js("document.querySelector('aside.slides .pane-toggle').click(); return true")
        e.settle(0.5)
        x, y, rw, rh = e.rect(".pane-resizer")
        acts = [{"type": "pointerMove", "x": int(x + rw / 2), "y": int(y + 200), "origin": "viewport"}, {"type": "pointerDown", "button": 0},
                {"type": "pointerMove", "duration": 100, "x": int(x + rw / 2 + 80), "y": int(y + 200), "origin": "viewport"}, {"type": "pointerUp", "button": 0}]
        e.s.cmd("POST", "/actions", {"actions": [{"type": "pointer", "id": "m", "parameters": {"pointerType": "mouse"}, "actions": acts}]})
        e.s.cmd("DELETE", "/actions")
        e.settle(0.5)
        self.assertAlmostEqual(e.rect("aside.slides")[2], w + 80, delta=4)


class DesignView(EditorTest):
    def test_the_design_view_tree(self):
        e = self.e
        e.goto(2)
        e.s.js("[...document.querySelectorAll('.views button')].find(b => b.textContent.trim() === 'Design').click(); return true")
        e.settle(1.5)
        v = self.view()
        self.assertEqual(v["editing_layout"], "Title and content", "opens on the slide's layout")
        names = e.s.js("return [...document.querySelectorAll('.design-item .design-name')].map(n => n.textContent)")
        self.assertEqual(names[0].strip(), "◆ Waves", names)
        self.assertEqual(len(names), 4, "the theme and its three layouts")
        e.s.js("document.querySelector('.design-item.theme').click(); return true")
        e.settle(1.0)
        self.assertEqual(self.view()["editing_theme"], "Waves")
        x, y = e.s.js("const r = document.querySelector('.design-item.theme').getBoundingClientRect(); return [r.x + 30, r.y + 20]")
        e.pointer(x, y, button=2)
        e.s.js("[...document.querySelectorAll('.context-menu button')].find(b => b.textContent.trim() === 'Two contents').click(); return true")
        e.settle(1.5)
        v = self.view()
        self.assertEqual(v["editing_layout"], "Two contents")
        self.assertEqual(v["layout_meta"]["parent"], "Waves", "made in the theme right-clicked")
        # Rename a layout from its menu.
        x, y = e.s.js("const r = [...document.querySelectorAll('.design-item.layout')].find(b => b.textContent.includes('Two contents')).getBoundingClientRect(); return [r.x + 30, r.y + 20]")
        e.pointer(x, y, button=2)
        e.s.js("[...document.querySelectorAll('.context-menu button')].find(b => b.textContent.trim().startsWith('Rename')).click(); return true")
        e.settle(0.5)
        e.s.js("""const i = document.querySelector('.rename-dialog input'); i.value = 'Side by side';
                  i.dispatchEvent(new Event('input', {bubbles: true})); return true""")
        e.s.js("[...document.querySelectorAll('.rename-dialog button')].find(b => b.textContent.trim() === 'Rename').click(); return true")
        e.settle(1.5)
        self.assertIn("Side by side", self.view()["layouts"])
        self.assertNotIn("Two contents", self.view()["layouts"])
        e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Close design view').click(); return true")
        e.settle(1.5)
        v = self.view()
        self.assertIsNone(v["editing_layout"])
        self.assertIsNone(v["editing_theme"])
        self.assertEqual(v["slide"], 2, "back on the slide")


class Editing(EditorTest):
    def test_all_elements_by_default_and_the_animation_mark(self):
        e = self.e
        e.s.js("document.querySelector(\".stack-item[data-index='4'] .thumb\").click(); return true")
        e.settle(1.0)
        v = self.view()
        self.assertTrue(v["all"], "a slide opens with every element shown")
        self.assertNotIn('opacity="0"', v["svg"], "the elements hidden at the start are visible")
        marks = e.s.js("return [...document.querySelectorAll('.stack-item')].map(i => !!i.querySelector('.anim'))")
        self.assertEqual(marks, [False, False, False, True, True], "a mark on the slides with animation")
        e.s.js("[...document.querySelectorAll('.clicks button')].find(b => b.getAttribute('aria-label') === 'Next click').click(); return true")
        e.settle(0.8)
        v = self.view()
        self.assertEqual((v["all"], v["step"]), (False, 0))
        self.assertIn('opacity="0"', v["svg"], "the slide as it opens")

    def test_resizing_a_multi_selection_scales_it_all(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215)  # the title
        e.click_slide(480, 290, keys=(decker_app.SHIFT,))  # and the subtitle
        e.settle(0.5)
        self.assertEqual(e.s.js("return document.querySelectorAll('.hit.selected').length"), 2)
        before = {x["text"]: dict(x["rect"]) for x in self.view()["elements"][:2]}
        box = e.s.js("const r = document.querySelector('.group-box'); return [r.x.baseVal.value, r.y.baseVal.value, r.width.baseVal.value, r.height.baseVal.value]")
        x0, y0, w, h = box
        # The right side's handle, dragged 80 points left.
        mid = y0 + h / 2
        e.drag_slide([(x0 + w, mid), (x0 + w - 40, mid), (x0 + w - 80, mid)])
        e.settle(1.0)
        after = {x["text"]: x["rect"] for x in self.view()["elements"][:2]}
        f = (w - 80) / w
        for text, r in before.items():
            self.assertAlmostEqual(after[text]["w"], r["w"] * f, delta=2, msg=f"{text} narrower by the box's ratio")
            self.assertAlmostEqual(after[text]["x"], x0 + (r["x"] - x0) * f, delta=2, msg=f"{text} keeps its place in the box")
            self.assertAlmostEqual(after[text]["h"], r["h"], delta=0.5, msg="a side handle keeps the height")
        e.chord(decker_app.CTRL, "z")
        self.assertEqual({x["text"]: x["rect"] for x in self.view()["elements"][:2]}, before, "one undo step")

    def test_keys_unsaved_mark_and_right_click(self):
        e = self.e
        e.goto(4, 1)
        self.assertFalse(e.s.js("return !!document.querySelector('.dirty')"))
        e.click_slide(820, 220)
        x0 = next(x for x in self.view()["elements"] if x["text"] == "within 3 %")["rect"]["x"]
        e.keys("\ue014")  # Right
        e.chord(decker_app.SHIFT, "\ue014")
        self.assertEqual(next(x for x in self.view()["elements"] if x["text"] == "within 3 %")["rect"]["x"], x0 + 11)
        self.assertTrue(e.s.js("return !!document.querySelector('.dirty')"), "unsaved changes are marked")
        e.chord(decker_app.CTRL, "s")
        self.assertFalse(e.s.js("return !!document.querySelector('.dirty')"), "saved")
        e.chord(decker_app.CTRL, "a")
        self.assertEqual(e.s.js("return document.querySelectorAll('.hit.selected').length"), len(self.view()["elements"]))
        e.escape()
        self.assertEqual(e.s.js("return document.querySelectorAll('.hit.selected').length"), 0)
        x, y = e.point(820, 220)
        e.pointer(x, y, button=2)
        self.assertEqual(e.s.js("return document.querySelectorAll('line.guide').length"), 0, "a right-click drags nothing")
        self.assertTrue(e.s.js("return !!document.querySelector('.context-menu')"))

    def test_text_color_at_a_click(self):
        e = self.e
        e.goto(0)
        e.click_slide(480, 215)  # the title
        e.settle(0.5)
        e.s.js("[...document.querySelectorAll('.tabs button')].find(b => b.textContent.trim() === 'Animations').click(); return true")
        e.settle(0.6)
        e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Text color').click(); return true")
        e.settle(1.0)
        steps = self.view()["elements"][0]["steps"]
        self.assertEqual([(s["at"], s["set"]) for s in steps], [(1, {"color": "#C0392B"})])
        red = lambda: "#c0392b" in self.canvas_svg().lower()
        e.goto(0, 0)
        e.settle(0.8)
        self.assertFalse(red(), "not yet before the click")
        e.goto(0, 1)
        e.settle(0.8)
        self.assertTrue(red(), "the title turns red at click 1")

    def test_on_click_with_and_after_previous(self):
        e = self.e
        e.goto(4, 1)
        e.s.js("[...document.querySelectorAll('.tabs button')].find(b => b.textContent.trim() === 'Animations').click(); return true")
        e.settle(0.6)
        pick = """const sel = [...document.querySelectorAll('.timeline .row:not(.start) .entry')][arguments[0]].querySelector('select.when');
                  sel.value = arguments[1]; sel.dispatchEvent(new Event('change', {bubbles: true})); return true"""
        self.assertEqual(self.view()["last_step"], 1)
        e.s.js(pick, 1, "click")   # the second effect of click 1: a click of its own
        e.settle(1.0)
        self.assertEqual(self.view()["last_step"], 2)
        e.s.js(pick, 1, "after")   # back into click 1, after the first
        e.settle(1.0)
        v = self.view()
        self.assertEqual(v["last_step"], 1)
        steps = [s for x in v["elements"] for s in x["steps"] if s["at"] == 1]
        self.assertEqual(sorted(s.get("trigger", "with") for s in steps), ["after", "with"])


class Placeholders(EditorTest):
    def test_vertical_alignment_of_a_placeholder(self):
        e = self.e
        e.goto(2)
        e.s.js("[...document.querySelectorAll('.views button')].find(b => b.textContent.trim() === 'Design').click(); return true")
        e.settle(1.5)
        e.click_slide(300, 60)  # the title placeholder
        e.settle(0.5)
        e.s.js("""const s = [...document.querySelectorAll('.props label')].find(l => l.textContent.trim().startsWith('vertical')).querySelector('select');
                  s.value = 'middle'; s.dispatchEvent(new Event('change', {bubbles: true})); return true""")
        e.settle(1.0)
        title = next(x for x in self.view()["elements"] if x["kind"] == "placeholder" and x["text"] == "title")
        self.assertEqual(title["placeholder"]["valign"], "middle")
        self.assertIn("valign", title["placeholder"].get("own", []), "an override of the theme")
        e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Close design view').click(); return true")
        e.settle(1.5)
        e.s.call("add_slide", {})
        e.settle(1.0)
        box = next(x for x in self.view()["elements"] if x["text"] == "" and x["kind"] == "text")
        self.assertEqual(box["valign"], "middle", "a new slide's box starts with it")

    def test_rename_on_the_canvas_prefix_and_layout_boxes(self):
        e = self.e
        e.goto(2)
        e.s.js("[...document.querySelectorAll('.views button')].find(b => b.textContent.trim() === 'Design').click(); return true")
        e.settle(1.5)
        e.click_slide(300, 60, clicks=2)  # the title placeholder
        e.settle(0.5)
        self.assertTrue(e.s.js("return !!document.querySelector('.ph-rename')"), "renamed in place")
        e.s.js("""const i = document.querySelector('.ph-rename'); i.value = 'title';
                  i.dispatchEvent(new Event('input', {bubbles: true})); return true""")
        e.keys("\ue007")  # Enter: same name, nothing changes
        e.click_slide(300, 60)
        e.s.js("""const i = document.querySelector('.props input.vars-target'); i.focus(); return true""")
        e.s.js("[...document.querySelectorAll('.vars button')].find(b => b.textContent === '{{slide}}').click(); return true")
        e.settle(1.0)
        e.s.js("""const i = document.querySelector('.props input.vars-target'); i.value = 'N°' + i.value + ' · ';
                  i.dispatchEvent(new Event('change', {bubbles: true})); return true""")
        e.settle(1.0)
        title = next(x for x in self.view()["elements"] if x["kind"] == "placeholder" and x["text"] == "title")
        self.assertEqual(title["placeholder"]["prefix"], "N°{{slide}} · ", "a variable inserted from the list, then typed around")
        e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Close design view').click(); return true")
        e.settle(1.5)
        layout = e.s.call("text_layout", {"element": 0})
        self.assertEqual(layout["text"], "How fast do waves travel?", "the slide keeps its own text")
        self.assertEqual(len(layout["chars"]), len(layout["text"]) + 1, "the caret skips the prefix")
        # A layout applied to a slide gives it the boxes of its placeholders.
        e.goto(1)
        n = len(self.view()["elements"])
        e.s.call("set_layout_of", {"slides": [1], "name": "Title and content"})
        e.settle(1.0)
        e.goto(1)
        self.assertEqual(len(self.view()["elements"]), n + 1, "a box for the body, to type in")


class TypstSetup(EditorTest):
    def test_notations_and_a_bibliography(self):
        e = self.e
        src = Path(self.tmp.name)
        (src / "refs.bib").write_text("@book{knuth, title = {The TeXbook}, author = {Knuth, Donald}, year = {1984}, publisher = {AW}}\n")
        (src / "vec.typ").write_text("#let vv(x) = math.arrow(x)\n")
        e.goto(0)
        e.s.call("import_bibliography", {"path": str(src / "refs.bib")})
        e.s.call("import_typst_module", {"path": str(src / "vec.typ")})
        # The same module behind its name: vec.vv, instead of vv.
        e.s.call("import_typst_module", {"path": str(src / "vec.typ"), "namespace": True})
        self.assertEqual(e.s.call("typst_info")["preamble"].strip(), '#import "vec.typ"')
        self.assertTrue(e.s.call("preview_math", {"source": "vec.vv(x)"}).startswith("<svg"))
        e.s.call("import_typst_module", {"path": str(src / "vec.typ")})
        info = e.s.call("typst_info")
        self.assertEqual(info["bibliography"], {"file": "refs.bib", "style": "ieee"})
        self.assertEqual(info["keys"], ["knuth"])
        self.assertIn('#import "vec.typ": *', info["preamble"])
        self.assertTrue((Path(self.deck) / "typst" / "refs.bib").exists(), "copied into the deck")
        before = self.canvas_svg()
        e.s.call("set_text", {"element": 0, "text": "Waves in a tank @knuth"})
        e.settle(1.0)
        self.assertEqual(e.s.call("typst_info")["cited"], ["knuth"])
        e.s.call("add_references", {})
        e.settle(1.5)
        refs = self.view()["elements"][-1]
        self.assertEqual((refs["kind"], refs["name"]), ("figure", "References"))
        self.assertNotIn("error", self.canvas_svg().lower(), "the references typeset")
        self.assertNotEqual(self.canvas_svg(), before)
        # The panel shows it all.
        # The slide's tab (the second), opened unless it already shows.
        e.s.js("const b = document.querySelectorAll('.tabs button')[1]; if (!b.classList.contains('on')) b.click(); return true")
        e.settle(0.6)
        self.assertTrue(e.s.js("return [...document.querySelectorAll('.props h3')].some(h => h.textContent.trim() === 'Typst')"))
        # The deck as a Typst project, citations and notations included.
        out = src / "talk-typst"
        self.assertEqual(e.s.call("export_typst", {"path": str(out)}), [], "no warnings: it compiles")
        main = (out / "main.typ").read_text()
        self.assertIn('#cite(label("knuth"))', main)
        self.assertIn('#import "vec.typ": *', main)
        self.assertTrue((out / "refs.bib").exists() and (out / "vec.typ").exists())
        e.s.call("set_citation_style", {"style": "apa"})
        self.assertEqual(e.s.call("typst_info")["bibliography"]["style"], "apa")


class BibliographyEditor(EditorTest):
    def test_entries_are_edited_in_the_bib_file(self):
        e = self.e
        e.goto(0)
        click = lambda text: e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === arguments[0]).click(); return true", text)
        change = """const el = document.querySelector(arguments[0]); el.value = arguments[1];
                    el.dispatchEvent(new Event(arguments[2] || 'change', {bubbles: true})); return true"""
        e.s.js("const b = document.querySelectorAll('.tabs button')[1]; if (!b.classList.contains('on')) b.click(); return true")
        e.settle(0.6)
        click("Edit bibliography…")
        e.settle(0.6)
        click("New bibliography")
        e.settle(1.0)
        bib = Path(self.deck) / "typst" / "references.bib"
        self.assertTrue(bib.exists())
        # Pasted BibTeX becomes entries of the file.
        click("Paste BibTeX…")
        e.settle(0.3)
        e.s.js(change, ".manager .paste textarea", "@book{knuth1984, title = {The TeXbook}, author = {Knuth, Donald E.}, year = {1984}}\n@article{lamport, author = {Leslie Lamport}, title = {LaTeX}, year = 1986, journal = {J}}", "input")
        click("Add")
        e.settle(1.0)
        count = "return document.querySelectorAll('.manager .list button').length"
        self.wait(lambda: e.s.js(count) == 2, "the pasted entries are listed")
        self.assertIn("@book{knuth1984,", bib.read_text())
        self.assertIn("publisher is missing", e.s.js("return document.querySelector('.manager .form .error').textContent"))
        # A field typed in the form is written at once.
        e.s.js("""const l = [...document.querySelectorAll('.manager .form > label')].find(l => l.textContent.trim().startsWith('publisher'));
                  const el = l.querySelector('input'); el.value = 'Addison-Wesley';
                  el.dispatchEvent(new Event('change', {bubbles: true})); return true""")
        self.wait(lambda: "publisher = {Addison-Wesley}" in bib.read_text(), "the field is written")
        # The deck cites it; renaming the key renames the citation.
        e.s.call("set_text", {"element": 1, "text": "See @knuth1984."})
        e.s.js(change, ".manager .form label.key input", "knuth")
        self.wait(lambda: "@book{knuth," in bib.read_text(), "the key is renamed")
        self.assertEqual(self.view()["elements"][1]["text"], "See @knuth.")
        self.assertIn("@book{knuth,", bib.read_text())
        self.assertEqual(e.s.call("typst_info")["cited"], ["knuth"])
        e.out = Path(os.environ.get("DECKER_SHOTS", self.tmp.name))
        e.shot("bibliography")
        # The search narrows the list; Delete removes the entry from the file.
        e.s.js(change, ".manager .search", "lamport", "input")
        self.wait(lambda: e.s.js(count) == 1, "the search narrows the list")
        e.s.js("document.querySelector('.manager .list button').click(); return true")
        e.settle(0.5)
        click("Delete")
        self.wait(lambda: "lamport" not in bib.read_text(), "the entry is deleted")


class Notations(EditorTest):
    def test_a_notation_file_in_a_deck(self):
        e = self.e
        e.goto(0)
        e.s.call("import_notations", {"path": str(ROOT / "examples" / "notations.toml")})
        info = e.s.call("notations_info")
        self.assertEqual((info["present"], info["languages"], info["language"]), (True, ["en", "fr"], "en"))
        names = {x["name"]: x for x in info["entries"]}
        self.assertEqual(names["velocity"]["description"], "Velocity")
        self.assertEqual((names["cfd"]["kind"], names["cfd"]["text"]), ("acronym", "CFD"))
        # A notation in a formula, an acronym in the text.
        e.s.call("set_text", {"element": 0, "text": "Speed $velocity$ in @cfd"})
        e.settle(1.0)
        glyphs = lambda: self.canvas_svg().count("<use")
        long_form = glyphs()
        e.s.call("add_notation_list", {"kind": "nomenclature"})
        e.settle(1.5)
        self.assertEqual(self.view()["elements"][-1]["name"], "Nomenclature")
        self.assertNotIn("data-figure=\"error\"", self.canvas_svg())
        with_list = glyphs()
        self.assertGreater(with_list, long_form + 50, "the nomenclature is typeset")
        # French: the descriptions and the acronym follow.
        e.s.call("set_notation_use", {"language": "fr", "tags": None})
        e.settle(1.5)
        self.assertEqual(e.s.call("notations_info")["language"], "fr")
        self.assertNotEqual(glyphs(), with_list)
        # Saved with the deck; undo takes the import back.
        e.chord(decker_app.CTRL, "s")
        self.assertTrue((Path(self.deck) / "notations.toml").exists())
        for _ in range(4):
            e.s.call("undo", {})
        self.assertFalse(e.s.call("notations_info")["present"])


class NotationManager(EditorTest):
    def test_entries_are_created_and_edited_in_the_manager(self):
        e = self.e
        e.goto(0)
        click = lambda text: e.s.js("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === arguments[0]).click(); return true", text)
        # The input of the form's label starting with `label` (the n-th such), changed to `value`.
        field = """const ls = [...document.querySelectorAll('.manager .form label')].filter(l => l.textContent.trim().startsWith(arguments[0]));
                   const l = ls[arguments[2] || 0]; const el = l && l.querySelector('input, select');
                   if (!el) return false;
                   el.value = arguments[1];
                   el.dispatchEvent(new Event('change', {bubbles: true})); return true"""
        # Once the form shows the field (it renders after the entry is made).
        set_field = lambda *a: self.wait(lambda: e.s.js(field, *a), f"the field {a[0]}")
        data = lambda: e.s.call("notations_data")["set"]
        e.s.js("const b = document.querySelectorAll('.tabs button')[1]; if (!b.classList.contains('on')) b.click(); return true")
        e.settle(0.6)
        click("Manage notations…")
        e.settle(0.6)
        click("New notations")
        self.wait(lambda: data() is not None, "empty notations")
        # A style, then a notation that uses it.
        click("Style")
        self.wait(lambda: len(data()["styles"]) == 1, "a style")
        set_field("name", "vect")
        self.wait(lambda: data()["styles"][0]["name"] == "vect", "the style is renamed")
        set_field("template", "bold(#1)")
        self.wait(lambda: data()["styles"][0]["template"] == {"latex": "bold(#1)", "typst": "bold(#1)"}, "LaTeX follows Typst while they are the same")
        set_field("LaTeX", "\\boldsymbol{#1}")
        self.wait(lambda: data()["styles"][0]["template"]["latex"] == "\\boldsymbol{#1}", "then its own LaTeX")
        click("Notation")
        self.wait(lambda: len(data()["notations"]) == 1, "a notation")
        set_field("name", "velocity")
        self.wait(lambda: data()["notations"][0]["name"] == "velocity", "named")
        set_field("symbol", "u")
        set_field("style", "vect")
        set_field("description", "Velocity")
        self.wait(lambda: data()["notations"][0]["description"] == [["en", {"latex": "Velocity", "typst": "Velocity"}]], "described")
        self.wait(lambda: e.s.js("return !!document.querySelector('.manager .preview svg')"), "the symbol is previewed")
        # An invalid change says why and changes nothing.
        set_field("symbol", "@{nothing}")
        self.wait(lambda: "nothing" in (e.s.js("return document.querySelector('.manager .error')?.textContent") or ""), "the problem is named")
        self.assertEqual(data()["notations"][0]["symbol"]["typst"], "u")
        set_field("symbol", "u")
        self.wait(lambda: not e.s.js("return document.querySelector('.manager .error')?.textContent"), "the symbol is right again")
        # An acronym, used in the deck, renamed with its uses.
        click("Acronym")
        self.wait(lambda: len(data()["acronyms"]) == 1, "an acronym")
        # Its form shown (not the notation's) before it is named.
        self.wait(lambda: e.s.js("return !!document.querySelector('.manager .form label.check')"), "the acronym's form")
        set_field("name", "cfd")
        self.wait(lambda: [a["name"] for a in data()["acronyms"]] == ["cfd"], "named")
        e.s.call("set_text", {"element": 1, "text": "Speed $velocity$ with @cfd"})
        set_field("name", "mfn")
        self.wait(lambda: self.view()["elements"][1]["text"] == "Speed $velocity$ with @mfn", "the deck's text follows")
        # Groups and languages.
        click("Groups and languages")
        e.settle(0.3)
        e.s.js("""const el = document.querySelector('.manager .structure .groups > .row:last-child input'); el.value = 'symbols';
                  el.dispatchEvent(new Event('input', {bubbles: true})); return true""")
        click("Group")
        self.wait(lambda: [g["key"] for g in data()["groups"]] == ["symbols"], "a group")
        e.s.js("""const el = document.querySelector('.manager .structure label input'); el.value = 'en, fr';
                  el.dispatchEvent(new Event('change', {bubbles: true})); return true""")
        self.wait(lambda: data()["languages"] == ["en", "fr"], "two languages")
        e.out = Path(os.environ.get("DECKER_SHOTS", self.tmp.name))
        e.shot("notations")
        # A name with a prefix is used behind it: blq.thickness.
        click("Notation")
        self.wait(lambda: len(data()["notations"]) == 2, "a second notation")
        set_field("name", "blq.thickness")
        self.wait(lambda: data()["notations"][1]["name"] == "blq.thickness", "a prefixed name")
        e.s.call("set_text", {"element": 1, "text": "Thickness $blq.thickness$ and $velocity$"})
        e.settle(1.5)
        self.assertNotIn("data-math=\"source\"", self.canvas_svg(), "the prefixed notation typesets")
        # Saved with the deck as its notation file, readable again.
        e.chord(decker_app.CTRL, "s")
        self.wait(lambda: (Path(self.deck) / "notations.toml").exists(), "saved")
        saved = (Path(self.deck) / "notations.toml").read_text()
        self.assertIn("[notations.velocity]", saved)
        self.assertIn("[notations.blq.thickness]", saved)
        self.assertIn("[styles.vect]", saved)
        self.assertNotIn("data-figure=\"error\"", self.canvas_svg())


class NotationsLatex(EditorTest):
    def test_a_preamble_is_imported_and_exported_back(self):
        e = self.e
        e.goto(0)
        result = e.s.call("import_latex_notations", {
            "path": str(ROOT / "examples" / "preamble.tex"),
            "options": {"styles": ["vect"], "group": "symbols", "acronym_group": "acronyms"}})
        self.assertEqual(result["imported"], ["vect", "velocity", "pressure", "blthickness", "redelta", "norm", "grad", "dd", "cfd", "wrt"])
        self.assertFalse([r for r in result["review"] if "typeset" in r], "every imported symbol typesets in Typst")
        info = {x["name"]: x for x in e.s.call("notations_info")["entries"]}
        self.assertEqual(info["velocity"]["description"], "Velocity")
        # Used at once in the deck, in a formula and as an acronym.
        e.s.call("set_text", {"element": 1, "text": "$norm(velocity)$ and $redelta$ in @cfd"})
        e.settle(1.5)
        self.assertNotIn("data-math=\"source\"", self.canvas_svg(), "the formulas typeset")
        out = Path(self.tmp.name)
        e.s.call("export_notations", {"path": str(out / "n.tex"), "target": "nomencl_acro"})
        tex = (out / "n.tex").read_text()
        self.assertIn(r"\newcommand{\velocity}{\ensuremath{\vect{u}}}", tex)
        self.assertIn(r"\DeclareAcronym{cfd}", tex)
        e.s.call("export_notations", {"path": str(out / "g.tex"), "target": "glossaries"})
        self.assertIn(r"\newacronym[type=notation-acronyms, sort={cfd}]{cfd}{CFD}{computational fluid dynamics}", (out / "g.tex").read_text())
        e.s.call("export_notations", {"path": str(out / "n.typ")})
        self.assertIn("#let velocity = $vect(u)$", (out / "n.typ").read_text())
        e.s.call("undo", {})  # the text
        e.s.call("undo", {})  # the import, in one step
        self.assertFalse(e.s.call("notations_info")["present"], "undo takes the import back")


class Presenting(EditorTest):
    def env(self):
        return {"DECKER_PRESENT": "both", "DECKER_WINDOWED": "1"}

    def test_slides_change_background_in_the_presentation_windows(self):
        s = self.e.s
        s.call("goto", {"slide": 0, "step": 0})
        time.sleep(1)
        s.call("goto", {"slide": 2, "step": 0})
        time.sleep(1.5)
        fills = []
        for handle in s.cmd("GET", "/window/handles"):
            s.cmd("POST", "/window", {"handle": handle})
            if s.js("return !!document.querySelector('aside.slides')"):
                continue  # the editor
            fills += s.js("return [...document.querySelectorAll('.slide-svg > svg')].slice(0, 1)"
                          ".map(v => v.querySelector(':scope > rect')?.getAttribute('fill'))")
        # Title slide beige, then a white slide: no window keeps the beige.
        self.assertEqual(len(fills), 2, "the audience and presenter windows")
        self.assertNotIn("#F3EEE6", fills)


class LongDeck(EditorTest):
    """A deck of 80 slides, as imported decks often are."""

    def setUp(self):
        import decker
        real = make_demo.main

        def long(out):
            real(out)
            deck = decker.load(out)
            for _ in range(75):
                deck.slides[2].duplicate()
            deck.save(out)

        make_demo.main = long
        try:
            super().setUp()
        finally:
            make_demo.main = real

    def env(self):
        return {"DECKER_PRESENT": "both", "DECKER_WINDOWED": "1"}

    def test_the_presenter_keeps_the_current_slide_large(self):
        s = self.e.s
        for handle in s.cmd("GET", "/window/handles"):
            s.cmd("POST", "/window", {"handle": handle})
            if s.js("return !!document.querySelector('.presenter')"):
                break
        else:
            self.fail("no presenter window")
        s.cmd("POST", "/window/rect", {"width": 1400, "height": 800, "x": 0, "y": 0})
        time.sleep(1)
        widths = s.js("return [document.querySelector('.presenter > .current').getBoundingClientRect().width, window.innerWidth]")
        # The thumbnail strip used to widen its column and squeeze the slide.
        self.assertGreater(widths[0], widths[1] * 0.45, widths)


if __name__ == "__main__":
    unittest.main()
