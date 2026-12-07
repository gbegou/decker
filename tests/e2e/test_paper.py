"""End-to-end tests of the written-document editor (see test_editor.py for
how they run)."""
import os
import shutil
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import decker_app  # noqa: E402
from decker_app import ALT, CTRL, ESCAPE, SHIFT  # noqa: E402

APP = os.environ.get("DECKER_APP", str(ROOT / "target" / "debug" / "deck-app"))
TAB = "\ue004"
LEFT, RIGHT, END, HOME, ENTER, BACKSPACE = "", "", "", "", "", ""


class PaperTest(unittest.TestCase):
    """Each test starts the app on a fresh copy of the example report."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name) / "report"
        shutil.copytree(ROOT / "examples" / "report", self.dir)
        # The user's words and dictionaries: a folder of the test's own.
        self.driver = decker_app.Driver(str(self.dir), DECKER_CONFIG_DIR=str(Path(self.tmp.name) / "config"))
        self.addCleanup(self.driver.close)
        self.addCleanup(self.tmp.cleanup)
        self.p = decker_app.Paper(APP)
        self.addCleanup(self.p.s.quit)

    def index(self, kind: str, nth: int = 0) -> int:
        return [i for i, b in enumerate(self.p.blocks()) if b["kind"] == kind][nth]

    def text(self, block: int) -> str:
        return self.p.s.call("paper_text", {"from": {"block": self.p.blocks()[block]["id"], "offset": 0},
                                            "to": {"block": self.p.blocks()[block]["id"], "offset": 100000}})


class Recovering(unittest.TestCase):
    def test_a_document_never_saved_is_offered_at_startup(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        config = Path(tmp.name) / "config"
        (config / "recovery").mkdir(parents=True)
        (config / "recovery" / "0123456789abcdef.md").write_text("+++\ntitle = \"Lost draft\"\n+++\n\nWords typed for an hour.\n")
        (config / "recovery" / "0123456789abcdef.json").write_text(
            '{"key": "0123456789abcdef", "title": "Lost draft", "file": "/nowhere/Untitled/paper.md", "placed": false, "time": 1796000000}')
        driver = decker_app.Driver("", DECKER_CONFIG_DIR=str(config))
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP, wait=".recover")
        self.addCleanup(p.s.quit)
        self.assertIn("Lost draft", p.s.js("return document.querySelector('.recover').innerText"))
        p.button("Recover")
        p.s.wait("return !!document.querySelector('.page')")
        view = p.view()
        self.assertTrue(view["dirty"])
        self.assertEqual(view["meta"]["title"], "Lost draft")
        block = view["blocks"][-1]["id"]
        self.assertEqual(p.s.call("paper_text", {"from": {"block": block, "offset": 0}, "to": {"block": block, "offset": 1000}}),
                         "Words typed for an hour.")


class Writing(PaperTest):
    def test_typing_selecting_and_undoing(self):
        p = self.p
        first = self.index("paragraph")
        before = self.text(first)
        count = len(p.blocks())
        p.click_text(first, 0)
        p.type("Hi! ")
        self.assertEqual(self.text(first), "Hi! " + before)
        self.assertTrue(p.view()["dirty"])
        # Enter splits the paragraph, Backspace joins it again.
        p.keys(ENTER)
        self.assertEqual((len(p.blocks()), self.text(first), self.text(first + 1)), (count + 1, "Hi! ", before))
        p.keys(BACKSPACE)
        self.assertEqual((len(p.blocks()), self.text(first)), (count, "Hi! " + before))
        # Shift+arrows select, typing replaces the selection.
        p.keys(HOME)
        p.chord(SHIFT, RIGHT)
        p.chord(SHIFT, RIGHT)
        self.assertEqual(p.s.js("return document.querySelectorAll('.selection-mark').length"), 1)
        p.type("Oh")
        self.assertEqual(self.text(first), "Oh! " + before)
        # A double click selects a word; Ctrl+B makes it bold in the page.
        p.click_text(first, 0, clicks=2)
        p.chord(CTRL, "b")
        self.assertTrue(p.s.js("return document.querySelector('button[aria-label=Bold]').classList.contains('on')"))
        # Undo steps back through all of it.
        for _ in range(12):
            p.chord(CTRL, "z")
        self.assertEqual(self.text(first), before)
        self.assertFalse(p.view()["can_undo"])

    def paste(self, text: str, html: str = ""):
        """What the window gets when the clipboard is pasted in the page."""
        self.p.s.js("""const data = new DataTransfer();
            data.setData('text/plain', arguments[0]);
            if (arguments[1]) data.setData('text/html', arguments[1]);
            document.querySelector('textarea.keys').dispatchEvent(
                new ClipboardEvent('paste', {clipboardData: data, bubbles: true, cancelable: true}));
            return true""", text, html)
        self.p.settle(0.8)

    def test_copy_and_paste(self):
        p = self.p
        first = self.index("paragraph")
        before = self.text(first)
        word = before.split()[0]
        # A bold word copied and pasted at the end of the paragraph stays bold.
        p.click_text(first, 0, clicks=2)
        p.chord(CTRL, "b")
        p.chord(CTRL, "c")
        p.settle(0.5)
        self.assertEqual(p.s.call("clipboard_text"), word)
        p.click_text(first, len(before))
        self.paste(word)
        self.assertEqual(self.text(first), before + word)
        block = p.blocks()[first]["id"]
        info = p.s.call("paper_style_info", {"from": {"block": block, "offset": len(before)},
                                             "to": {"block": block, "offset": len(before) + len(word)}})
        self.assertTrue(info["bold"])
        # As plain text (Ctrl+Shift+V): it takes the style of where it lands.
        p.chord(CTRL, SHIFT, "v")
        p.settle(0.8)
        self.assertEqual(self.text(first), before + word + word)
        # Formatted text from another program, in an empty paragraph.
        count = len(p.blocks())
        p.keys(ENTER)
        self.paste("ignored", "<html><body><!--StartFragment--><h2>Pasted <b>title</b></h2>"
                   "<p>Some <i>text</i>\n here.</p><ul><li>one</li><li>two<ol><li>deep</li></ol></li></ul>"
                   "<table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table>"
                   "<p>The end</p><!--EndFragment--></body></html>")
        blocks = p.blocks()[first + 1:first + 8]
        self.assertEqual([b["kind"] for b in blocks],
                         ["heading", "paragraph", "list_item", "list_item", "list_item", "table", "paragraph"])
        self.assertEqual((blocks[0]["level"], self.text(first + 1), self.text(first + 2)),
                         (2, "Pasted title", "Some text here."))
        self.assertEqual(blocks[5]["rows"], [["a", "b"], ["1", "2"]])
        self.assertEqual(len(p.blocks()), count + 7)
        # A selected table (Escape, from its text) is copied whole, and pasted after itself.
        table = first + 6
        p.click_text(table, 1)
        p.keys("\ue00c")
        p.chord(CTRL, "c")
        p.settle(0.5)
        self.assertEqual(p.s.call("clipboard_text"), "a\tb\n1\t2")
        self.paste("a\tb\n1\t2")
        blocks = p.blocks()
        self.assertEqual((blocks[table + 1]["kind"], blocks[table + 1]["rows"]), ("table", [["a", "b"], ["1", "2"]]))
        self.assertEqual(len(blocks), count + 8)
        # Ctrl+X cuts it.
        p.chord(CTRL, "x")
        p.settle(0.5)
        self.assertEqual(len(p.blocks()), count + 7)

    def test_typing_in_a_caption(self):
        p = self.p
        table = self.index("table")
        caption = lambda: p.blocks()[table]["caption"]
        self.assertEqual(caption(), "Measured speeds.")
        count = len(p.blocks())
        # A click on the caption puts the caret in it: typing goes there.
        p.click_text(table, 8)
        self.assertEqual(p.s.js("return document.querySelectorAll('.caret-mark').length"), 1)
        self.assertEqual(p.s.js("return document.querySelectorAll('.block-mark').length"), 0)
        p.type(" wave")
        self.assertEqual(caption(), "Measured wave speeds.")
        # Arrows move in it, Shift selects, Ctrl+I styles.
        p.keys(HOME)
        p.chord(SHIFT, RIGHT)
        p.type("m")
        self.assertEqual(caption(), "measured wave speeds.")
        p.click_text(table, 3, clicks=2)
        p.chord(CTRL, "i")
        self.assertIn("*measured*", (lambda: (p.chord(CTRL, "s"), (self.dir / "paper.md").read_text())[1])())
        # Backspace at its start leaves it as it is; Enter goes on in a paragraph after the table.
        p.keys(HOME, BACKSPACE)
        self.assertEqual((caption(), len(p.blocks())), ("measured wave speeds.", count))
        p.keys(ENTER)
        p.type("After.")
        blocks = p.blocks()
        self.assertEqual((len(blocks), blocks[table + 1]["kind"], self.text(table + 1)), (count + 1, "paragraph", "After."))

    def test_a_reference_to_the_page_of_a_table(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        p.click_text(para, len(text) - 1)
        p.keys(END)
        p.type(" See @tab:speeds[page].")
        p.settle(1.5)
        self.assertTrue(self.text(para).endswith(" See @tab:speeds[page]."), self.text(para)[-80:])
        self.assertEqual(p.view()["errors"], [])
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("See page~\\pageref{tab:speeds}.", main)

    def test_a_wide_table_goes_on_a_landscape_page(self):
        p = self.p
        table = self.index("table")
        p.click_text(table, 3)
        p.settle(0.5)
        p.s.js("const c = document.querySelector('input[aria-label=\"Landscape page\"]'); c.click(); return true")
        p.settle(1.5)
        self.assertTrue(p.blocks()[table]["landscape"])
        view = p.view()
        self.assertEqual(view["errors"], [])
        self.assertTrue(any(page["width"] > page["height"] for page in view["pages"]))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("Table: Measured speeds. {#tab:speeds landscape}", saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\begin{landscape}", main)

    def test_typing_in_the_cells_of_a_table(self):
        p = self.p
        table = self.index("table")
        rows = lambda: p.blocks()[table]["rows"]
        self.assertEqual(self.text(table), "Measured speeds.\nDepth (cm)\tSpeed (m/s)\n2\t0.44\n10\t0.99")
        # A click in a cell puts the caret there.
        p.click_text(table, 41)
        self.assertEqual(p.s.js("return document.querySelectorAll('.caret-mark').length"), 1)
        self.assertEqual(p.s.js("return document.querySelectorAll('.block-mark').length"), 0)
        p.type("5")
        self.assertEqual(rows()[1], ["25", "0.44"])
        # Backspace stays in the cell; Tab goes to the next one, and makes a row after the last.
        p.keys(HOME, BACKSPACE, END)
        self.assertEqual(rows()[1], ["25", "0.44"])
        p.keys(TAB)
        p.type("1")
        p.keys(TAB, TAB, TAB)
        p.type("20")
        p.keys(TAB)
        p.type("1.4")
        self.assertEqual(rows(), [["Depth (cm)", "Speed (m/s)"], ["25", "0.441"], ["10", "0.99"], ["20", "1.4"]])
        # Shift+Tab goes back; Enter goes down the column.
        p.chord(SHIFT, TAB)
        p.type("0")
        p.click_text(table, 17)
        p.keys(ENTER)
        p.type("!")
        self.assertEqual([r[0] for r in rows()], ["Depth (cm)", "25!", "10", "200"])
        # Undo takes the typing back, cell by cell.
        p.chord(CTRL, "z")
        self.assertEqual(rows()[1][0], "25")
        # Styles apply in a cell, and the table is saved as it was typed.
        p.click_text(table, 19, clicks=2)
        p.chord(CTRL, "b")
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("**Depth**", saved)
        self.assertIn("| 200", saved)
        self.assertEqual(p.blocks()[table]["caption"], "Measured speeds.")
        # Escape selects the table itself.
        p.keys("\ue00c")
        self.assertEqual(p.s.js("return document.querySelectorAll('.block-mark').length"), 1)

    def test_blocks_layout_and_saving(self):
        p = self.p
        # A click on an equation selects it: its source is typed in the panel.
        eq = self.index("equation")
        p.click_text(eq)
        self.assertEqual(p.s.js("return document.activeElement.className"), "source svelte-" + p.s.js(
            "return document.activeElement.className.split('svelte-')[1]"))
        p.keys(END)
        p.type(" + 1")
        time.sleep(0.6)
        self.assertTrue(p.blocks()[eq]["source"].endswith(" + 1"))
        self.assertEqual(p.view()["errors"], [])
        # A table from the toolbar, after the equation.
        p.button("Table")
        blocks = p.blocks()
        self.assertEqual(blocks[eq + 1]["kind"], "table")
        self.assertEqual(blocks[eq + 1]["rows"], [["A", "B"], ["", ""]])
        # The block menu turns a paragraph into a section.
        para = self.index("paragraph", 1)
        p.click_text(para, 3)
        p.chord(CTRL, "", "2")
        self.assertEqual((p.blocks()[para]["kind"], p.blocks()[para]["level"]), ("heading", 2))
        # Another layout: two columns.
        p.button("Layout")
        p.s.js("const el = document.querySelector('.panel select'); el.value = 'Two-column article';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        time.sleep(1.0)
        view = p.view()
        self.assertEqual((view["layout"]["columns"], len(view["pages"][0]["columns"])), (2, 2))
        # The lines numbered in the margin.
        p.s.js("const box = [...document.querySelectorAll('.panel label.check')]"
               ".find(l => l.textContent.trim() === 'Line numbers').querySelector('input');"
               "box.click(); return true")
        time.sleep(1.0)
        self.assertTrue(p.view()["layout"].get("line_numbers"))
        self.assertEqual(p.view()["errors"], [])
        # Tables called "Tab." and numbered I, II…
        p.s.js("const el = [...document.querySelectorAll('.panel label')].find(l => l.textContent.startsWith('Tables are called'))"
               ".querySelector('input'); el.value = 'Tab.'; el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        time.sleep(1.0)
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Tables numbered I, II, III')"
               ".querySelector('input').click(); return true")
        time.sleep(1.0)
        layout = p.view()["layout"]
        self.assertEqual((layout.get("table_name"), layout.get("roman_tables")), ("Tab.", True))
        self.assertEqual(p.view()["errors"], [])
        # Figures and tables numbered by section: Table 2.I.
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Figures and tables numbered by section')"
               ".querySelector('input').click(); return true")
        time.sleep(1.0)
        self.assertTrue(p.view()["layout"].get("figures_by_section"))
        self.assertEqual(p.view()["errors"], [])
        # Ctrl+S writes the Markdown file; the exports write theirs.
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn(" + 1 $$", saved.replace("\n", " "))
        self.assertIn("columns = 2", saved)
        self.assertIn("line_numbers = true", saved)
        self.assertFalse(p.view()["dirty"])
        p.s.call("paper_export", {"kind": "pdf", "path": str(self.dir / "out.pdf")})
        self.assertTrue((self.dir / "out.pdf").read_bytes().startswith(b"%PDF"))
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\begin{document}", main)
        self.assertIn("\\linenumbers", main)
        self.assertIn("\\counterwithin{figure}{section}", main)
        self.assertIn("\\renewcommand{\\thetable}{\\thesection.\\Roman{table}}", main)
        p.s.call("paper_export", {"kind": "pandoc", "path": str(self.dir / "pandoc")})
        md = (self.dir / "pandoc" / "paper.md").read_text()
        self.assertTrue(md.startswith("---\n"))
        self.assertIn("$$", md)

    def test_a_table_of_contents_from_the_toolbar(self):
        p = self.p
        first = self.index("heading")
        p.click_text(first, 2)
        p.button("Contents")
        p.button("Table of contents")
        p.button("Contents")
        p.button("List of figures")
        sources = [b["source"] for b in p.blocks() if b["kind"] == "raw"]
        self.assertIn("#outline()", sources)
        self.assertTrue(any(s.startswith("#outline(title: [List of Figures]") for s in sources), sources)
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("```typst\n#outline()\n```\n```latex\n\\tableofcontents\n```", saved)

    def test_misspelled_words_are_underlined_and_corrected(self):
        p = self.p
        para = self.index("paragraph")
        p.click_text(para, 0)
        p.type("Tnak and zorbleck ")
        time.sleep(0.8)
        view = p.view()
        bid = p.blocks()[para]["id"]
        wrong = [(m["start"], m["end"]) for m in view["misspelled"] if m["block"] == bid]
        self.assertIn((0, 4), wrong)
        self.assertIn((9, 17), wrong)
        self.assertGreater(p.s.js("return document.querySelectorAll('.spell-mark').length"), 0)
        # A right click on the word: what could replace it.
        def menu(offset):
            x, y = p.spot(para, offset)
            p.s.js("const el = document.elementFromPoint(arguments[0], arguments[1]);"
                   "el.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true, clientX: arguments[0], clientY: arguments[1]}));"
                   "return true", x + 1, y)
            p.settle(0.8)
            return p.s.js("return [...document.querySelectorAll('.context-menu.spelling button')].map(b => b.innerText.trim())")
        items = menu(2)
        self.assertIn("Tank", items)
        p.button("Tank")
        self.assertTrue(self.text(para).startswith("Tank and zorbleck "), self.text(para))
        # Ignored, the other word is right until the app closes.
        self.assertIn("Ignore all", menu(12))
        p.button("Ignore all")
        bid = p.blocks()[para]["id"]
        self.assertEqual([m for m in p.view()["misspelled"] if m["block"] == bid and m["start"] < 20], [])
        # The underlines can be turned off.
        p.button("Document")
        p.s.js("const l = [...document.querySelectorAll('label.check')].find(l => l.textContent.includes('Underline misspelled'));"
               "l.querySelector('input').click(); return true")
        p.settle(0.5)
        self.assertEqual(p.s.js("return document.querySelectorAll('.spell-mark').length"), 0)
        # And on again (the setting stays with the computer).
        p.s.js("const l = [...document.querySelectorAll('label.check')].find(l => l.textContent.includes('Underline misspelled'));"
               "l.querySelector('input').click(); return true")
        p.settle(0.5)
        self.assertEqual(p.s.js("return localStorage.getItem('decker.spelling')"), "on")

    def test_comments_on_passages(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        # Selected words, then Comment and its text in the Comments tab.
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.button("Comment")
        self.assertEqual(p.s.js("return document.querySelector('.comment-draft blockquote').innerText"), "depth")
        p.type("Which depth?")
        p.button("Add comment")
        comments = p.view()["comments"]
        self.assertEqual(len(comments), 1)
        c = comments[0]
        self.assertEqual((c["quote"], c["text"]), ("depth", "Which depth?"))
        self.assertEqual((c["place"]["start"], c["place"]["end"]), (start, start + 5))
        self.assertGreater(p.s.js("return document.querySelectorAll('.comment-mark').length"), 0)
        # A reply, then resolved: off the page.
        p.s.js("document.querySelector('.comment-card').click(); return true")
        p.settle(0.5)
        p.s.js("const i = document.querySelector('.reply-input'); i.focus(); return true")
        p.type("The water's." + ENTER)
        p.settle(0.8)
        self.assertEqual(p.view()["comments"][0]["replies"][0]["text"], "The water's.")
        p.button("Resolve")
        self.assertTrue(p.view()["comments"][0]["resolved"])
        self.assertEqual(p.s.js("return document.querySelectorAll('.comment-mark').length"), 0)
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("[[comments]]", saved)
        self.assertIn('quote = "depth"', saved)

    def test_links_on_words(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.chord(CTRL, "k")
        p.settle(0.3)
        self.assertEqual(p.s.js("return document.querySelector('.link-bar input').value"), "depth")
        p.type("example.org/tank" + ENTER)
        p.settle(0.8)
        linked = self.text(para)
        self.assertIn("[depth](https://example.org/tank)", linked)
        self.assertEqual(p.view()["errors"], [])
        # The caret in it: Ctrl+K changes it, or takes the link away.
        p.click_text(para, start + 2)
        p.chord(CTRL, "k")
        p.settle(0.3)
        self.assertEqual(p.s.js("return document.querySelectorAll('.link-bar input')[1].value"), "https://example.org/tank")
        p.button("Remove link")
        p.settle(0.8)
        self.assertEqual(self.text(para), text)
        p.chord(CTRL, "z")
        p.settle(0.8)
        p.chord(CTRL, "s")
        self.assertIn("[depth](https://example.org/tank)", (self.dir / "paper.md").read_text())

    def test_the_word_count(self):
        p = self.p
        words = p.view()["words"]
        self.assertGreater(words, 10)
        self.assertIn(f"{words} words", p.s.js("return document.querySelector('footer .count').textContent"))
        # Five words selected: the count shows them with the document's.
        para = self.index("paragraph")
        p.click_text(para, 0)
        p.chord(CTRL, SHIFT, RIGHT)
        p.chord(CTRL, SHIFT, RIGHT)
        p.chord(CTRL, SHIFT, "g")
        p.settle(0.5)
        rows = p.s.js("return [...document.querySelectorAll('.word-count tbody tr')]"
                      ".map(r => [...r.children].map(c => c.textContent.trim()))")
        self.assertEqual(rows[0][0], "Selection")
        self.assertEqual(rows[0][1], "2")
        self.assertEqual(rows[1][:2], ["Text", str(words)])
        p.keys(ESCAPE)
        p.settle(0.3)
        self.assertEqual(p.s.js("return document.querySelectorAll('.word-count').length"), 0)
        # A click on the status bar opens it too; with no selection, the
        # document's count alone.
        p.click_text(para, 0)
        p.s.js("document.querySelector('footer .count').click(); return true")
        p.settle(0.5)
        self.assertEqual(p.s.js("return document.querySelector('.word-count tbody tr th').textContent"), "Text")

    def test_a_page_break_from_the_keyboard(self):
        p = self.p
        pages = len(p.view()["pages"])
        para = self.index("paragraph")
        text = self.text(para)
        middle = text.index(" ", len(text) // 2)
        p.click_text(para, middle)
        p.chord(CTRL, ENTER)
        p.settle(1.0)
        blocks = p.blocks()
        self.assertEqual((blocks[para + 1]["kind"], blocks[para + 1]["source"]), ("raw", "#pagebreak()"))
        self.assertEqual(self.text(para) + self.text(para + 2), text)
        # The text after it starts the next page, at its top.
        first = blocks[para]["geometry"]["rects"][0]
        after = blocks[para + 2]["geometry"]["rects"][0]
        self.assertEqual(after["page"], blocks[para]["geometry"]["rects"][-1]["page"] + 1)
        self.assertLess(after["y"], 100)
        self.assertGreater(first["y"], 0)
        self.assertEqual(p.s.js("return document.querySelectorAll('.break-label').length"), 1)
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "page-break.png"))
        # Backspace at the start of the text after it takes it away.
        p.keys(BACKSPACE)
        p.settle(1.0)
        self.assertEqual(len(p.view()["pages"]), pages)
        self.assertEqual(self.text(para) + self.text(para + 1), text)
        self.assertEqual(p.s.js("return document.querySelectorAll('.break-label').length"), 0)

    def test_words_are_put_in_the_index(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.chord(ALT, SHIFT, "x")
        p.settle(0.3)
        self.assertEqual(p.s.js("return document.querySelector('.link-bar input').value"), "")
        p.button("Add to index")
        p.settle(0.5)
        # The caret in it: the toolbar shows it, and its term changes.
        p.click_text(para, start + 2)
        p.settle(0.5)
        self.assertTrue(p.s.js("return document.querySelector('button[aria-label=\"Index entry\"]').classList.contains('on')"))
        p.button("Index entry")
        p.settle(0.3)
        p.type("Depth, of water" + ENTER)
        p.settle(0.8)
        p.button("Contents")
        p.button("Index")
        sources = [b["source"] for b in p.blocks() if b["kind"] == "raw"]
        self.assertIn("#decker-index()", sources)
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn('[depth]{index="Depth, of water"}', saved)
        self.assertIn("```typst\n#decker-index()\n```\n```latex\n\\printindex\n```", saved)

    def test_changes_are_tracked_then_accepted(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        p.chord(CTRL, SHIFT, "e")
        p.settle(0.5)
        self.assertTrue(p.view()["meta"]["track_changes"])
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.type("level")
        p.settle(0.8)
        # The old word stays, struck; the new one after it.
        self.assertEqual(self.text(para), text.replace("depth", "depthlevel", 1))
        self.assertEqual(p.view()["changes"], 1)
        self.assertEqual(p.view()["errors"], [])
        self.assertIn("Changes (1)", p.s.js("return document.querySelector('.toolbar, header').innerText"))
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "tracked-changes.png"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("track_changes = true", saved)
        self.assertIn("[depth]{deletion", saved)
        self.assertIn("[level]{insertion", saved)
        # Selected from the menu, then accepted.
        p.click_text(para, 0)
        p.button("Changes (1)")
        p.button("Next change")
        p.settle(0.3)
        p.button("Changes (1)")
        p.button("Accept")
        p.settle(0.8)
        self.assertEqual(self.text(para), text.replace("depth", "level", 1))
        self.assertEqual(p.view()["changes"], 0)

    def test_a_column_is_aligned_right(self):
        p = self.p
        table = self.index("table")
        p.click_text(table, 3)
        p.s.js("const el = document.querySelector('.panel select[aria-label=\"Alignment of column 2\"]'); el.value = 'right';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[table]["align"], ["left", "right"])
        self.assertEqual(p.view()["errors"], [])
        # A width for the first column, in percent of the text's.
        p.s.js("const el = document.querySelector('.panel input[aria-label=\"Width of column 1\"]'); el.value = '40';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[table]["widths"], [0.4])
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("--:|", (self.dir / "paper.md").read_text())
        self.assertIn("widths=40%", (self.dir / "paper.md").read_text())

    def test_a_row_and_a_column_at_a_cell(self):
        p = self.p
        table = self.index("table")
        before = p.blocks()[table]["rows"]
        # The caret in the last cell, on the page: the panel acts there.
        p.click_text(table, len(self.text(table)) - 2)
        p.settle(0.5)
        self.assertTrue(p.s.js("return [...document.querySelectorAll('.panel button')].some((b) => b.title == 'Remove column 2')"))
        pick = ("document.querySelector('.panel input[aria-label=\"Row %d, column %d\"]')"
                ".dispatchEvent(new MouseEvent('mousedown', {bubbles: true}));")
        press = "[...document.querySelectorAll('.panel button')].find((b) => b.title == '%s').click(); return true"
        p.s.js(pick % (1, 1) + press % "Add a row under row 1")
        p.settle(1.0)
        rows = p.blocks()[table]["rows"]
        self.assertEqual(rows, [before[0], ["", ""]] + before[1:])
        p.s.js(pick % (1, 1) + press % "Remove column 1")
        p.settle(1.0)
        self.assertEqual(p.blocks()[table]["rows"], [[r[1]] for r in rows])
        self.assertEqual(p.view()["errors"], [])

    def test_two_cells_are_merged_and_split(self):
        p = self.p
        table = self.index("table")
        p.click_text(table, 3)
        p.settle(0.5)
        # A cell, then shift-click on the next one: both picked, merged.
        p.s.js("document.querySelector('.panel input[aria-label=\"Row 1, column 1\"]').focus();"
               "document.querySelector('.panel input[aria-label=\"Row 1, column 2\"]')"
               ".dispatchEvent(new MouseEvent('mousedown', {bubbles: true, shiftKey: true})); return true")
        p.settle(0.3)
        p.s.js("[...document.querySelectorAll('.panel button')].find((b) => b.textContent.trim() == 'Merge cells').click(); return true")
        p.settle(1.0)
        b = p.blocks()[table]
        self.assertEqual(b["spans"], [{"row": 0, "column": 0, "rows": 1, "columns": 2}])
        self.assertEqual(b["rows"][0][1], "")
        self.assertEqual(p.view()["errors"], [])
        # The merged cell is one input over two columns.
        self.assertFalse(p.s.js("return !!document.querySelector('.panel input[aria-label=\"Row 1, column 2\"]')"))
        p.chord(CTRL, "s")
        self.assertIn("span=A1:B1", (self.dir / "paper.md").read_text())
        p.s.js("document.querySelector('.panel input[aria-label=\"Row 1, column 1\"]')"
               ".dispatchEvent(new MouseEvent('mousedown', {bubbles: true}));"
               "[...document.querySelectorAll('.panel button')].find((b) => b.textContent.trim() == 'Split cells').click(); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[table]["spans"], [])

    def test_a_figure_takes_an_alternative_text(self):
        p = self.p
        figure = self.index("figure")
        p.click_text(figure, 3)
        p.settle(0.5)
        p.s.js("const t = document.querySelector('textarea[aria-label=\"Alternative text\"]');"
               "t.value = 'A long tank, a wavemaker at one end';"
               "t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[figure]["alt"], "A long tank, a wavemaker at one end")
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn('fig-alt="A long tank, a wavemaker at one end"', saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("alt={A long tank, a wavemaker at one end}", main)

    def test_a_figure_is_cropped(self):
        p = self.p
        figure = self.index("figure")
        p.click_text(figure, 3)
        p.settle(0.5)
        p.s.js("const t = document.querySelector('input[aria-label=\"Crop\"]');"
               "t.value = '10 0 5 20';"
               "t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[figure]["crop"], [10, 0, 5, 20])
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn('trim="10 0 5 20"', (self.dir / "paper.md").read_text())
        # Emptied, the picture is whole again.
        p.s.js("const t = document.querySelector('input[aria-label=\"Crop\"]');"
               "t.value = ''; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[figure]["crop"], [])

    def test_a_figure_of_two_panels(self):
        p = self.p
        figure = self.index("figure")
        caption = p.blocks()[figure]["caption"]
        # What "Add a panel…" does once a picture is chosen (a file dialog
        # the test cannot answer); undone and redone in the editor, it
        # shows there.
        fid = p.blocks()[figure]["id"]
        p.s.call("paper_edit", {"op": {"op": "panel", "block": fid, "path": str(self.dir / "figures" / "tank.fig.json")},
                                "known": []})
        p.chord(CTRL, "z")
        p.settle(0.8)
        p.chord(CTRL, "y")
        p.settle(0.8)
        p.click_text(figure, 3)
        b = p.blocks()[figure]
        self.assertEqual([x["src"] for x in b["panels"]], ["figures/tank.fig.json"] * 2)
        self.assertEqual((b["src"], b["caption"]), ("", caption))
        # The caption of a panel is typed on the page, under its picture.
        p.click_text(figure, len(caption) + 2)
        p.type("Storm.")
        p.settle(1.0)
        self.assertEqual([x["caption"] for x in p.blocks()[figure]["panels"]], ["", "Storm."])
        # Its label in the panel.
        p.s.js("const el = [...document.querySelectorAll('.panel fieldset.subfigure label')].filter((l) => l.textContent.startsWith('Label'))[1]"
               ".querySelector('input'); el.value = 'fig:storm';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[figure]["panels"][1]["label"], "fig:storm")
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "panels.png"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("::: {.subfigures #fig:tank}\n![](figures/tank.fig.json)\n![Storm.](figures/tank.fig.json){#fig:storm}\n", saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\caption{Storm.}\n  \\label{fig:storm}", main)
        # Removed, the panel leaves a figure of one picture.
        p.s.js("[...document.querySelectorAll('.panel fieldset.subfigure button')].find((b) => b.innerText.trim() === 'Remove').click(); return true")
        p.settle(1.0)
        b = p.blocks()[figure]
        self.assertEqual((b["panels"], b["src"], b["caption"]), ([], "figures/tank.fig.json", caption))

    def test_a_paragraph_becomes_a_lemma(self):
        p = self.p
        para = self.index("paragraph", 1)
        text = self.text(para)
        p.click_text(para, 3)
        p.button("Paragraph")
        p.button("Lemma")
        p.settle(1.0)
        b = p.blocks()[para]
        self.assertEqual((b["kind"], b["theorem"]), ("theorem", "lemma"))
        self.assertEqual(self.text(para), text)
        # Its name and label in the panel; its text typed on the page.
        p.s.js("const el = document.querySelector('.panel input[placeholder=Stokes]'); el.value = 'Depth';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.s.js("const el = document.querySelector('.panel input[placeholder=\"thm:main\"]'); el.value = 'lem:depth';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle(1.0)
        p.click_text(para, 0)
        p.type("So ")
        p.settle(1.0)
        b = p.blocks()[para]
        self.assertEqual((b["name"], b["label"], self.text(para)), ("Depth", "lem:depth", "So " + text))
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "lemma.png"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("::: {.lemma #lem:depth name=Depth}\nSo ", saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\begin{lemma}[Depth]\\label{lem:depth}\nSo ", main)

    def test_level_one_headings_become_chapters(self):
        p = self.p
        pages = len(p.view()["pages"])
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Level 1 headings are chapters')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("chapters"))
        self.assertEqual(view["errors"], [])
        # Each chapter starts a page.
        self.assertGreater(len(view["pages"]), pages)
        headings = [b for b in view["blocks"] if b["kind"] == "heading" and b["level"] == 1]
        starts = [h["geometry"]["lines"][0]["page"] for h in headings]
        self.assertGreater(len(starts), 1)
        self.assertEqual(len(set(starts)), len(starts))
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "chapters.png"))
        p.chord(CTRL, "s")
        self.assertIn("chapters = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("{report}", main)
        self.assertIn("\\chapter{", main)

    def test_the_front_matter_is_numbered_in_roman_numerals(self):
        p = self.p
        pages = len(p.view()["pages"])
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Front matter numbered i, ii, iii')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("roman_front_matter"))
        self.assertEqual(view["errors"], [])
        # The main matter starts a page: the title is on a page of its own.
        self.assertGreaterEqual(len(view["pages"]), pages)
        first = next(b for b in view["blocks"] if b["kind"] == "heading" and b["level"] == 1)
        self.assertEqual(first["geometry"]["lines"][0]["page"], 1)
        p.chord(CTRL, "s")
        self.assertIn("roman_front_matter = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\pagenumbering{roman}", main)
        self.assertIn("\\pagenumbering{arabic}", main)

    def test_a_numbered_list_starts_at_a_number(self):
        p = self.p
        item = self.index("list_item")
        p.click_text(item, 3)
        p.button("Bulleted list")
        p.button("Numbered list")
        p.settle(1.0)
        self.assertTrue(p.blocks()[item]["ordered"])
        p.button("Block")
        p.s.js("const t = document.querySelector('input[aria-label=\"Number from\"]');"
               "t.value = '4'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.blocks()[item]["start"], 4)
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("4. a wavemaker", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("\\setcounter{enumi}{3}", (self.dir / "latex" / "main.tex").read_text())

    def test_the_notes_become_endnotes(self):
        p = self.p
        para = self.index("paragraph")
        p.click_text(para, 3)
        p.type("x^[A side remark.")
        p.type("] ")
        self.assertIn("^[A side remark.]", self.text(para))
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Endnotes instead of footnotes')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("endnotes"))
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("endnotes = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\endnote{A side remark.}", main)
        self.assertIn("\\theendnotes", main)
        p.s.call("paper_export", {"kind": "typst", "path": str(self.dir / "typst")})
        self.assertIn("#decker-endnotes(", (self.dir / "typst" / "main.typ").read_text())

    def test_a_two_sided_layout_mirrors_its_margins(self):
        p = self.p
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Two-sided, for binding')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("two_sided"))
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("two_sided = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "typst", "path": str(self.dir / "typst")})
        self.assertIn("inside:", (self.dir / "typst" / "main.typ").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("twoside", (self.dir / "latex" / "main.tex").read_text())

    def test_the_title_takes_a_page_of_its_own(self):
        p = self.p
        self.assertEqual(p.blocks()[0]["geometry"]["lines"][0]["page"], 0)
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Title on a page of its own')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("title_page"))
        self.assertEqual(view["errors"], [])
        # The text starts on the page after the title's.
        self.assertEqual(p.blocks()[0]["geometry"]["lines"][0]["page"], 1)
        p.chord(CTRL, "s")
        self.assertIn("title_page = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("titlepage", (self.dir / "latex" / "main.tex").read_text())

    def test_tables_are_ruled_round_every_cell(self):
        p = self.p
        p.button("Layout")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Tables ruled round every cell')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertTrue(view["layout"].get("table_grid"))
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("table_grid = true", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\hline", main)
        self.assertNotIn("\\toprule", main)

    def test_headings_are_numbered_in_roman_numerals(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('select[aria-label=\"Heading numbering\"]');"
               "t.value = 'I.A.1'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        view = p.view()
        self.assertEqual(view["layout"].get("heading_numbering"), "I.A.1")
        self.assertEqual(view["errors"], [])
        p.s.js("const t = document.querySelector('input[aria-label=\"Heading font\"]');"
               "t.value = 'DejaVu Sans'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        self.assertEqual(p.view()["layout"].get("heading_font"), "DejaVu Sans")
        p.s.js("[...document.querySelectorAll('.panel label.check')].find(l => l.textContent.trim() === 'Equation numbers on the left')"
               ".querySelector('input').click(); return true")
        p.settle(1.5)
        self.assertTrue(p.view()["layout"].get("equation_numbers_left"))
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "layout-tab.png"))
        p.chord(CTRL, "s")
        self.assertIn('heading_numbering = "I.A.1"', (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\Roman{section}", main)
        self.assertIn("leqno", main)

    def test_numbered_lists_take_letters_inside(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('select[aria-label=\"List numbering\"]');"
               "t.value = '(1)(a)(i)'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        view = p.view()
        self.assertEqual(view["layout"].get("list_numbering"), "(1)(a)(i)")
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn('list_numbering = "(1)(a)(i)"', (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "typst", "path": str(self.dir / "typst")})
        self.assertIn('set enum(numbering: "(1)(a)(i)")', (self.dir / "typst" / "main.typ").read_text())

    def test_footnotes_take_symbols(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('select[aria-label=\"Footnote numbering\"]');"
               "t.value = '*'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        view = p.view()
        self.assertEqual(view["layout"].get("footnote_numbering"), "*")
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn('footnote_numbering = "*"', (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("\\fnsymbol{footnote}", (self.dir / "latex" / "main.tex").read_text())

    def test_hyphenation_can_be_turned_off(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('input[aria-label=\"Hyphenated\"]');"
               "t.click(); return true")
        p.settle(1.5)
        view = p.view()
        self.assertIs(view["layout"].get("hyphenate"), False)
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn("hyphenate = false", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "typst", "path": str(self.dir / "typst")})
        self.assertIn("set text(hyphenate: false)", (self.dir / "typst" / "main.typ").read_text())

    def test_the_layout_comes_from_a_word_template(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('input[aria-label=\"Hyphenated\"]');"
               "t.click(); return true")
        p.settle(1.0)
        # A Word template of this layout, then another layout, then the template's again.
        template = self.dir.parent / "house.dotx"
        p.s.call("paper_export", {"kind": "docx", "path": str(template)})
        p.s.call("paper_layout_from", {"path": str(template)})
        p.settle(1.5)
        view = p.view()
        self.assertEqual(view["layout"]["name"], "house")
        self.assertIs(view["layout"].get("hyphenate"), False)
        self.assertEqual(view["errors"], [])
        # Undone as one edit.
        p.chord(CTRL, "z")
        p.settle(1.0)
        self.assertNotEqual(p.view()["layout"]["name"], "house")

    def test_a_table_goes_across_the_columns(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = [...document.querySelectorAll('select')].find((s) => [...s.options].some((o) => o.text === 'Two-column article'));"
               "t.value = 'Two-column article'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        self.assertEqual(p.view()["layout"]["columns"], 2)
        table = next(b for b in p.view()["blocks"] if b["kind"] == "table")
        p.s.call("paper_edit", {"op": {"op": "wide", "block": table["id"], "on": True}, "known": []})
        p.settle(1.5)
        view = p.view()
        self.assertTrue(next(b for b in view["blocks"] if b["id"] == table["id"])["wide"])
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertRegex((self.dir / "paper.md").read_text(), r"Table: .*\bwide\b")
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("\\begin{table*}", (self.dir / "latex" / "main.tex").read_text())

    def test_a_watermark_crosses_every_page(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('input[aria-label=\"Watermark\"]');"
               "t.value = 'DRAFT'; t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.5)
        view = p.view()
        self.assertEqual(view["layout"].get("watermark"), "DRAFT")
        self.assertEqual(view["errors"], [])
        p.chord(CTRL, "s")
        self.assertIn('watermark = "DRAFT"', (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("\\SetWatermarkText{DRAFT}", (self.dir / "latex" / "main.tex").read_text())

    def test_a_paragraph_takes_a_style_of_the_document_s_own(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('textarea[aria-label=\"Typst definitions\"]');"
               "t.focus(); t.value = '#let note(body) = block(fill: luma(230), inset: 8pt, body)';"
               "t.dispatchEvent(new Event('input', { bubbles: true })); t.blur(); return true")
        p.settle(1.5)
        self.assertEqual(p.view()["paragraph_styles"], ["note"])
        para = self.index("paragraph", 1)
        text = self.text(para)
        p.click_text(para, 3)
        p.button("Paragraph")
        p.button("note")
        p.settle(1.0)
        block = p.blocks()[para]
        self.assertEqual((block["kind"], block["style"]), ("styled", "note"))
        self.assertEqual(self.text(para), text)
        view = p.view()
        self.assertEqual(view["errors"], [])
        # Typed in, it stays in the style; Enter goes on in it.
        p.click_text(para, 0)
        p.type("So ")
        p.settle(1.0)
        p.click_text(para, len("So " + text) - 1)
        p.keys(END)
        p.keys(ENTER)
        p.type("More.")
        p.settle(1.0)
        self.assertEqual(p.blocks()[para + 1]["kind"], "styled")
        self.assertEqual(self.text(para + 1), "More.")
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("::: {custom-style=note}\nSo " + text, saved)
        self.assertIn("#let note(body)", saved)

    def test_words_are_highlighted_and_no_longer(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.button("Highlight")
        p.settle(1.0)
        self.assertEqual(p.view()["errors"], [])
        self.assertTrue(p.s.js("return document.querySelector('button[aria-label=\"Highlight\"]').classList.contains('on')"))
        p.chord(CTRL, "s")
        self.assertIn("[depth]{.mark}", (self.dir / "paper.md").read_text())
        # The shortcut takes it off again.
        p.chord(CTRL, SHIFT, "h")
        p.chord(CTRL, "s")
        self.assertNotIn("{.mark}", (self.dir / "paper.md").read_text())

    def test_words_take_a_character_style_of_the_document_s_own(self):
        p = self.p
        p.button("Layout")
        p.s.js("const t = document.querySelector('textarea[aria-label=\"Typst definitions\"]');"
               "t.focus(); t.value = '#let term(it) = text(fill: blue, it)';"
               "t.dispatchEvent(new Event('input', { bubbles: true })); t.blur(); return true")
        p.settle(1.5)
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.button("Character style")
        p.button("term")
        p.settle(1.0)
        self.assertEqual(p.view()["errors"], [])
        # The caret in the words: the menu names their style.
        p.click_text(para, start + 2)
        p.settle(0.5)
        self.assertTrue(p.s.js("return [...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'term')"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("[depth]{custom-style=term}", saved)

    def test_the_pdf_is_pdf_a_when_the_layout_asks(self):
        p = self.p
        p.button("Layout")
        p.s.js("const s = document.querySelector('select[aria-label=\"PDF standard\"]'); s.value = 'a-2b';"
               "s.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.view()["layout"].get("pdf_standard"), "a-2b")
        p.s.call("paper_export", {"kind": "pdf", "path": str(self.dir / "archive.pdf")})
        pdf = (self.dir / "archive.pdf").read_bytes()
        self.assertIn(b"pdfaid:part", pdf)

    def test_an_accessible_pdf_wants_its_pictures_described(self):
        p = self.p
        p.button("Layout")
        p.s.js("const s = document.querySelector('select[aria-label=\"PDF standard\"]'); s.value = 'ua-1';"
               "s.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        self.assertEqual(p.view()["layout"].get("pdf_standard"), "ua-1")
        # The tank's drawing has no alternative text yet: the export says so.
        failed = p.s.call("paper_export", {"kind": "pdf", "path": str(self.dir / "read.pdf")})
        self.assertIn("fig:tank has no alternative text", str(failed))
        figure = self.index("figure")
        p.click_text(figure, 3)
        p.settle(0.5)
        p.button("Block")
        p.settle(0.3)
        p.s.js("const t = document.querySelector('textarea[aria-label=\"Alternative text\"]');"
               "t.value = 'A long tank, a wavemaker at one end';"
               "t.dispatchEvent(new Event('change', { bubbles: true })); return true")
        p.settle(1.0)
        p.s.call("paper_export", {"kind": "pdf", "path": str(self.dir / "read.pdf")})
        self.assertIn(b"pdfuaid:part", (self.dir / "read.pdf").read_bytes())

    def test_a_paragraph_becomes_a_quotation(self):
        p = self.p
        para = self.index("paragraph", 1)
        text = self.text(para)
        p.click_text(para, 3)
        p.button("Paragraph")
        p.button("Quotation")
        p.settle(1.0)
        self.assertEqual(p.blocks()[para]["kind"], "quote")
        self.assertEqual(self.text(para), text)
        # Typed on the page; Enter at its end, twice, leaves the quotation.
        p.click_text(para, 0)
        p.type("So ")
        p.settle(1.0)
        p.click_text(para, len("So " + text) - 1)
        p.keys(END)
        p.keys(ENTER)
        p.keys(ENTER)
        p.type("Out.")
        p.settle(1.0)
        blocks = p.blocks()
        self.assertEqual((blocks[para]["kind"], self.text(para)), ("quote", "So " + text))
        self.assertEqual((blocks[para + 1]["kind"], self.text(para + 1)), ("paragraph", "Out."))
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "quotation.png"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("\n> So ", saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\begin{quote}\nSo ", main)

    def test_a_listing_of_code(self):
        p = self.p
        para = self.index("paragraph")
        p.click_text(para, 3)
        p.button("Listing")
        p.settle(0.5)
        code = para + 1
        self.assertEqual(p.blocks()[code]["kind"], "code")
        # Its code is typed in the panel, which has the focus; Tab indents.
        self.assertIn("source", p.s.js("return document.activeElement.className"))
        p.type("def f(x):")
        p.keys(ENTER, TAB)
        p.type("return x")
        p.settle(1.0)
        self.assertEqual(p.blocks()[code]["source"], "def f(x):\n    return x")
        p.s.js("const el = document.querySelector('.panel input[list=code-languages]'); el.value = 'python';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.s.js("const el = [...document.querySelectorAll('.panel label')].find((l) => l.textContent.startsWith('Label'))"
               ".querySelector('input'); el.value = 'lst:f';"
               "el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle(1.0)
        b = p.blocks()[code]
        self.assertEqual((b["language"], b["label"]), ("python", "lst:f"))
        # An empty caption is written in the panel first; then typed on the page, under the code.
        p.s.js("const el = [...document.querySelectorAll('.panel label')].find((l) => l.textContent.startsWith('Caption'))"
               ".querySelector('textarea'); el.value = 'The function';"
               "el.dispatchEvent(new Event('input', {bubbles: true})); el.blur(); return true")
        p.settle(1.0)
        geometry = p.blocks()[code]["geometry"]
        self.assertGreater(geometry["lines"][0]["y"], geometry["rects"][0]["y"] + 20)
        p.click_text(code, len("The function"))
        p.type(".")
        p.settle(1.0)
        self.assertEqual(p.blocks()[code]["caption"], "The function.")
        self.assertEqual(p.view()["errors"], [])
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "listing.png"))
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("```python\ndef f(x):\n    return x\n```\nListing: The function. {#lst:f}\n", saved)
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        main = (self.dir / "latex" / "main.tex").read_text()
        self.assertIn("\\begin{lstlisting}[language=Python, caption={The function.}, label={lst:f}]", main)

    def test_character_styles_from_the_keyboard_and_the_toolbar(self):
        p = self.p
        para = self.index("paragraph")
        text = self.text(para)
        start = text.index("depth")
        p.click_text(para, start)
        for _ in range(5):
            p.chord(SHIFT, RIGHT)
        p.chord(CTRL, "u")
        p.settle(0.6)
        self.assertEqual(p.s.js("return document.querySelector('button[aria-label=Underline]').classList.contains('on')"), True)
        p.s.js("document.querySelector('button[aria-label=Superscript]').click(); return true")
        p.settle(0.8)
        self.assertEqual(p.s.js("return document.querySelector('button[aria-label=Superscript]').classList.contains('on')"), True)
        if os.environ.get("DECKER_SHOTS"):
            p.s.screenshot(os.path.join(os.environ["DECKER_SHOTS"], "character-styles.png"))
        # Ctrl+= lowers it instead; again, it is back on the line.
        p.chord(CTRL, "=")
        p.chord(CTRL, "=")
        p.chord(CTRL, SHIFT, "x")
        self.assertEqual(p.view()["errors"], [])
        p.chord(CTRL, "s")
        saved = (self.dir / "paper.md").read_text()
        self.assertIn("[depth]{underline strike}", saved)

    def test_changes_lost_when_decker_stops_are_recovered(self):
        p = self.p
        para = self.index("paragraph")
        before = self.text(para)
        p.click_text(para, 0)
        p.type("Kept ")
        p.settle(0.5)
        p.s.call("paper_autosave", {})
        # decker stops with the changes not saved.
        self.driver.close()
        config = Path(self.tmp.name) / "config"
        self.driver = decker_app.Driver(str(self.dir), DECKER_CONFIG_DIR=str(config))
        self.addCleanup(self.driver.close)
        p = self.p = decker_app.Paper(APP)
        self.addCleanup(p.s.quit)
        # The document opened again offers them back.
        p.s.wait("return !!document.querySelector('.dialog.recovery')")
        self.assertEqual(self.text(para), before)
        p.button("Restore them")
        p.settle(0.8)
        self.assertEqual(self.text(para), "Kept " + before)
        self.assertTrue(p.view()["dirty"])
        p.chord(CTRL, "s")
        p.settle(0.5)
        self.assertIn("Kept " + before[:20], (self.dir / "paper.md").read_text())
        self.assertEqual(list((config / "recovery").glob("*.md")), [], "saved: no copy is left")

    def test_appendices_start_at_a_section(self):
        p = self.p
        sections = [i for i, b in enumerate(p.blocks()) if b["kind"] == "heading" and b["level"] == 1 and b["numbered"]]
        last = sections[-1]
        p.click_text(last, 2)
        time.sleep(0.3)
        check = ("const l = [...document.querySelectorAll('.panel label.check')]"
                 ".find(l => l.textContent.trim() === 'Appendices start here');")
        self.assertTrue(p.s.js(check + "if (!l) return false; l.querySelector('input').click(); return true"),
                        "a section offers to start the appendices")
        time.sleep(0.8)
        self.assertTrue(p.blocks()[last]["appendix"])
        self.assertEqual(p.view()["errors"], [])
        # A paragraph does not offer it.
        p.click_text(self.index("paragraph"), 2)
        time.sleep(0.3)
        self.assertFalse(p.s.js(check + "return !!l"))
        p.chord(CTRL, "s")
        self.assertIn(".appendix}", (self.dir / "paper.md").read_text())
        p.s.call("paper_export", {"kind": "latex", "path": str(self.dir / "latex")})
        self.assertIn("\\appendix\n", (self.dir / "latex" / "main.tex").read_text())

    def test_a_typst_template_typesets_the_document(self):
        p = self.p
        tpl = Path(self.tmp.name) / "tpl"
        tpl.mkdir()
        (tpl / "journal.typ").write_text(
            "#let template(title: none, abstract: none, body) = {\n"
            "  set page(width: 300pt, height: 420pt, margin: 20pt)\n"
            "  text(size: 16pt)[JOURNAL #title]\n  body\n}\n")
        (tpl / "broken.typ").write_text("#let template(..args, body) = { nonsense-call(); body }\n")
        self.assertEqual(p.s.call("paper_add_template", {"path": str(tpl / "journal.typ")}), 2)
        p.settle()
        view = p.view()
        self.assertEqual(view["layout"]["typst_template"], "journal.typ")
        self.assertEqual((view["pages"][0]["width"], view["pages"][0]["height"]), (300, 420))
        self.assertIsNone(view.get("template_error"))
        # Typing still goes into the text (and the window takes the new view).
        first = self.index("paragraph")
        p.click_text(first, 0)
        p.type("Hi ")
        self.assertTrue(self.text(first).startswith("Hi "), self.text(first))
        p.settle()
        p.button("Layout")
        self.assertEqual(p.s.js("return [...document.querySelectorAll('.panel select')].map(s => s.value)")[1], "journal.typ")
        # A broken template: the layout's settings, and the error in the panel.
        p.s.js("const el = document.querySelectorAll('.panel select')[1];"
               "el.value = 'broken.typ'; el.dispatchEvent(new Event('change', {bubbles: true})); return true")
        p.settle()
        time.sleep(0.5)
        view = p.view()
        self.assertEqual(view["layout"]["typst_template"], "broken.typ")
        self.assertIn("nonsense-call", view.get("template_error") or "")
        self.assertIn("not applied", p.s.js("return document.querySelector('.template-error').innerText"))
        self.assertGreater(view["pages"][0]["width"], 500)

    def test_find_and_replace(self):
        p = self.p
        first = self.index("paragraph")
        p.click_text(first, 0)
        count = len(p.s.call("paper_find", {"query": "wave", "case": False}))
        self.assertGreater(count, 2)
        p.chord(CTRL, "f")
        p.s.wait("return document.activeElement?.getAttribute('aria-label') === 'Find'")
        p.type("wave")
        shown = lambda: p.s.js("return document.querySelector('.find-bar .count').innerText")  # noqa: E731
        self.assertEqual(shown(), f"1 of {count}")
        self.assertEqual(p.s.js("return document.querySelectorAll('.found-mark').length >= 1"), True)
        p.keys(ENTER)
        self.assertEqual(shown(), f"2 of {count}")
        p.chord(SHIFT, ENTER)
        self.assertEqual(shown(), f"1 of {count}")
        # One occurrence replaced, then the rest; one undo brings them back.
        p.s.js("document.querySelector('.find-bar input[aria-label=\"Replace with\"]').focus()")
        p.type("swell")
        p.keys(ENTER)
        self.assertEqual(len(p.s.call("paper_find", {"query": "wave", "case": False})), count - 1)
        self.assertEqual(shown(), f"1 of {count - 1}")
        p.button("Replace all")
        self.assertEqual(p.s.call("paper_find", {"query": "wave", "case": False}), [])
        self.assertEqual(len(p.s.call("paper_find", {"query": "swell", "case": False})), count)
        self.assertEqual(p.view()["errors"], [])
        p.keys(decker_app.ESCAPE)
        self.assertIsNone(p.s.js("return document.querySelector('.find-bar')"))
        p.chord(CTRL, "z")
        self.assertEqual(len(p.s.call("paper_find", {"query": "wave", "case": False})), count - 1)


class Sections(PaperTest):
    def test_a_section_is_moved_and_shifted_from_the_outline(self):
        p = self.p
        outline = lambda: [(o["level"], o["text"]) for o in p.view()["outline"]]
        before = outline()
        self.assertEqual([t for _, t in before][:3], ["Introduction", "Method", "Results"])
        # The caret in Results: its tools show; ↑ puts it before Method, with its text.
        p.s.js("[...document.querySelectorAll('.outline .entry')].find(b => b.textContent.startsWith('Results')).click(); return true")
        p.settle()
        tools = "[...document.querySelectorAll('.section-tools button')].find(b => b.title.startsWith(arguments[0])).click(); return true"
        p.s.js(tools, "Move the section before")
        p.settle(0.8)
        self.assertEqual([t for _, t in outline()][:3], ["Introduction", "Results", "Method"])
        # → makes it a subsection of Introduction; ← back.
        p.s.js(tools, "A level down")
        p.settle(0.8)
        self.assertEqual(outline()[1], (2, "Results"))
        p.s.js(tools, "A level up")
        p.settle(0.8)
        self.assertEqual(outline()[1], (1, "Results"))
        # The same from the text: Alt+Shift+Down puts it after Method, Alt+Shift+Up back.
        p.chord(ALT, SHIFT, "\ue015")
        self.assertEqual([t for _, t in outline()][:3], ["Introduction", "Method", "Results"])
        p.chord(ALT, SHIFT, "\ue013")
        self.assertEqual([t for _, t in outline()][:3], ["Introduction", "Results", "Method"])
        # Dragged onto Introduction: first.
        p.s.js("""
            const entries = [...document.querySelectorAll('.outline .entry')];
            const from = entries.find(b => b.textContent.startsWith('Results'));
            const to = entries.find(b => b.textContent.startsWith('Introduction')).parentElement;
            const data = new DataTransfer();
            from.dispatchEvent(new DragEvent('dragstart', {bubbles: true, dataTransfer: data}));
            to.dispatchEvent(new DragEvent('dragover', {bubbles: true, cancelable: true, dataTransfer: data}));
            to.dispatchEvent(new DragEvent('drop', {bubbles: true, cancelable: true, dataTransfer: data}));
            return true""")
        p.settle(0.8)
        self.assertEqual([t for _, t in outline()][:3], ["Results", "Introduction", "Method"])
        self.assertEqual(p.view()["errors"], [])
        # Each move is one step to undo.
        for _ in range(6):
            p.chord(CTRL, "z")
            p.settle(0.5)
        self.assertEqual(outline(), before)


class Scholarly(PaperTest):
    def test_names_notes_and_the_bibliography(self):
        p = self.p
        first = self.index("paragraph")
        p.click_text(first, 0)
        # `@` offers the labels; Enter takes the first that matches.
        p.type("@eq")
        # The list follows what is typed, a moment later.
        p.s.wait("return document.querySelectorAll('.completion button').length === 1", 5)
        self.assertEqual(p.s.js("return [...document.querySelectorAll('.completion button')].map(b => b.innerText.split('\\n')[0])"),
                         ["@eq:dispersion"])
        p.keys(ENTER)
        p.type(" ")
        self.assertTrue(self.text(first).startswith("@eq:dispersion In shallow"))
        self.assertIsNone(p.s.js("return document.querySelector('.completion')"))
        # A footnote: its source while the caret is in it, its mark after.
        p.type("x^[A note.")
        inside = p.s.js("return document.querySelector('.page .sheet').innerHTML.length")
        p.type("] ")
        self.assertIn("^[A note.]", self.text(first))
        view = p.view()
        self.assertEqual(view["errors"], [])
        self.assertNotEqual(p.s.js("return document.querySelector('.page .sheet').innerHTML.length"), inside)
        # A bibliography made from the Document tab, an entry pasted, cited by its key.
        p.button("Document")
        p.button("New bibliography")
        p.s.wait("return !!document.querySelector('.manager, .modal')")
        self.assertEqual(p.view()["bibliography"], {"file": "references.bib", "style": "ieee"})
        p.s.call("paper_bib_merge", {"text": "@book{doe, title={Tanks}, author={Doe, Jo}, year={1999}}"})
        self.assertEqual(p.view()["keys"], ["doe"])
        self.assertTrue((self.dir / "typst" / "references.bib").read_text().startswith("@book{doe"))
        # A journal's CSL style, copied into typst/ and offered by its title.
        csl = Path(self.tmp.name) / "waves.csl"
        csl.write_text('<?xml version="1.0"?><style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0">'
                       '<info><title>Journal of Waves</title><id>w</id><updated>2020-01-01T00:00:00+00:00</updated></info>'
                       '<citation><layout><text variable="citation-number"/></layout></citation>'
                       '<bibliography><layout><text variable="title"/></layout></bibliography></style>')
        self.assertEqual(p.s.call("paper_add_citation_style", {"path": str(csl)}), "Journal of Waves")
        view = p.view()
        self.assertEqual(view["bibliography"]["style"], "waves.csl")
        self.assertIn(["waves.csl", "Journal of Waves (waves.csl)"], view["styles"])
        self.assertTrue((self.dir / "typst" / "waves.csl").is_file())
        self.assertEqual(view["errors"], [])
        # A citation of a page, typed in the text.
        at = {"block": p.blocks()[first]["id"], "offset": 0}
        p.s.call("paper_edit", {"op": {"op": "type", "from": at, "to": at, "text": "Cf. @doe[p. 3]. "}, "known": []})
        p.settle(0.8)
        self.assertTrue(self.text(first).startswith("Cf. @doe[p. 3]. "))
        self.assertEqual(p.view()["errors"], [])

    def test_notations(self):
        p = self.p
        first = self.index("paragraph")
        before = self.text(first)
        file = Path(self.tmp.name) / "symbols.toml"
        file.write_text("[notations.speed]\nsymbol = 'c_0'\ndescription = 'wave speed'\n"
                        "[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n")
        self.assertEqual(p.s.call("paper_import_notations", {"path": str(file)}), 2)
        self.assertTrue((self.dir / "notations.toml").exists())
        p.click_text(first, 0)
        p.button("Document")
        p.s.wait("return document.querySelectorAll('.notation-list button').length === 2")
        # A click types the notation as a formula, the acronym as a reference.
        for i in (0, 1):
            p.s.js("document.querySelectorAll('.notation-list button')[arguments[0]].click()", i)
            p.settle(0.8)
        self.assertEqual(self.text(first), "$speed$@cfd" + before)
        self.assertEqual(p.view()["errors"], [])
        # The lists of the notations, one after the other from the block of the caret, typeset on the page.
        count = len(p.blocks())
        p.button("Symbols")
        p.settle(0.8)
        p.button("Acronyms")
        p.settle(0.8)
        blocks = p.blocks()
        self.assertEqual(len(blocks), count + 2)
        self.assertEqual([b["source"] for b in blocks[first + 1:first + 3]],
                         ["#notation-nomenclature()", "#notation-acronyms()"])
        self.assertEqual(p.view()["errors"], [])
        # The manager opens on the document's notations.
        p.button("Manage notations…")
        p.s.wait("return !!document.querySelector('.manager, .modal')")
        self.assertIn("speed", p.s.js("return document.body.innerText"))


class Drawings(PaperTest):
    def test_a_drawing_is_made_and_edited_with_the_slide_tools(self):
        p = self.p
        count = len(p.blocks())
        p.click_text(self.index("paragraph"), 0)
        p.button("Drawing")
        # The slide editor, on the drawing alone.
        p.s.wait("return !!document.querySelector('.drawing-bar')")
        p.settle()
        file = self.dir / "figures" / "drawing-1.fig.json"
        self.assertTrue(file.exists())
        self.assertTrue(p.s.call("paper_drawing", {}).endswith("drawing-1.fig.json"))
        self.assertFalse(p.s.js("return !!document.querySelector('.page')"))
        p.invoke("add_shape", {"kind": "ellipse"})
        self.assertIn("Discard changes", p.s.js("return document.body.innerText"))
        # What only a presentation has is not offered; the canvas has a size.
        text = p.s.js("return document.body.innerText")
        self.assertNotIn("Present", text)
        self.assertNotIn("Animations", text)
        # (The tab's button closes the panel when it shows that tab already.)
        shown = lambda: "CANVAS" in p.s.js("return document.body.innerText").upper()
        for _ in range(3):
            if not shown():
                p.button("Drawing")
        self.assertTrue(shown())
        p.invoke("set_canvas", {"width": 300, "height": 120})
        # Going back saves the drawing and shows the document with its figure.
        p.button("Back to the document")
        p.s.wait("return !!document.querySelector('.page')")
        p.settle()
        self.assertIn('"kind": "ellipse"', file.read_text())
        self.assertIn('"width": 300.0,\n  "height": 120.0', file.read_text())
        blocks = p.blocks()
        self.assertEqual(len(blocks), count + 1)
        figure = [b for b in blocks if b["kind"] == "figure" and b.get("src", "").endswith("drawing-1.fig.json")]
        self.assertEqual(len(figure), 1)
        self.assertIsNone(p.s.call("paper_drawing", {}))
        # Again from the figure's panel; what is discarded is not saved.
        p.button("Edit drawing…")
        p.s.wait("return !!document.querySelector('.drawing-bar')")
        p.settle()
        p.invoke("add_shape", {"kind": "rectangle"})
        p.button("Discard changes")
        p.s.wait("return !!document.querySelector('.page')")
        self.assertNotIn('"kind": "rectangle"', file.read_text())


class Preview(PaperTest):
    def test_the_preview_with_latex(self):
        p = self.p
        # What is typed and not saved is in the preview too.
        p.click_text(self.index("paragraph"), 0)
        p.type("Typed. ")
        p.button("LaTeX")
        p.s.wait("return !!document.querySelector('.latex-preview')")
        p.s.wait("return !document.querySelector('.latex-preview header').innerText.includes('running')", 120)
        text = p.s.js("return document.querySelector('.latex-preview').innerText")
        if "No LaTeX on this computer" in text:
            print("no LaTeX here: the pages of the preview are not checked")
        else:
            self.assertRegex(text, r"(pdf|lua|xe)latex · \d+ pages? · ")
            self.assertGreaterEqual(p.s.js("return document.querySelectorAll('.latex-preview .sheet svg image').length"), 1)
            self.assertNotIn("LaTeX stopped on", text)
            folder = Path(p.s.js("return document.querySelector('.latex-preview .folder').innerText"))
            self.assertIn("Typed. In shallow water", (folder / "main.tex").read_text())
            p.button("Refresh")
            p.s.wait("return !document.querySelector('.latex-preview header').innerText.includes('running')", 120)
            self.assertTrue(p.s.js("return !!document.querySelector('.latex-preview .sheet')"))
        # Back to the document, where typing goes on.
        p.button("Close")
        self.assertFalse(p.s.js("return !!document.querySelector('.latex-preview')"))
        p.type("More. ")
        self.assertTrue(self.text(self.index("paragraph")).startswith("Typed. More. "))


class Import(unittest.TestCase):
    def test_a_latex_document_is_imported(self):
        # The application opened on a LaTeX file reads it into a folder of its name.
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        shutil.copytree(ROOT / "examples" / "latex-article", Path(tmp.name) / "article")
        folder = str(Path(tmp.name) / "article" / "article")
        driver = decker_app.Driver(str(Path(tmp.name) / "article" / "article.tex"))
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP)
        self.addCleanup(p.s.quit)
        p.s.wait("return !!document.querySelector('.dialog.imported')")
        report = p.s.js("return document.querySelector('.dialog.imported').innerText")
        self.assertIn(folder, report)
        self.assertIn("3 commands of the formulas are now notations", report)
        p.button("Close")
        p.settle()
        self.assertFalse(p.s.js("return !!document.querySelector('.dialog.imported')"))
        # The same from the File menu, for another document.
        p.button("File")
        self.assertTrue(p.s.js("return [...document.querySelectorAll('.context-menu.file button')].some(b => b.innerText === 'Import LaTeX…')"))
        p.button("File")
        view = p.view()
        self.assertEqual(view["meta"]["title"], "Waves in a stratified fluid: an example")
        self.assertEqual(view["errors"], [])
        self.assertEqual(len(view["pages"]), 2)
        kinds = [b["kind"] for b in p.blocks()]
        for kind in ("heading", "equation", "list_item", "figure", "table"):
            self.assertIn(kind, kinds)
        self.assertEqual([o["text"] for o in view["outline"]][:2], ["Introduction", "Method"])
        self.assertTrue((Path(folder) / "paper.md").is_file() and (Path(folder) / "assets" / "tank.png").is_file())
        # The document is the open one: typing goes into it, and saving writes its folder.
        p.click_text(kinds.index("paragraph"), 0)
        p.type("Read. ")
        p.chord(CTRL, "s")
        p.settle()
        self.assertFalse(p.view()["dirty"])
        self.assertIn("Read. Internal waves", (Path(folder) / "paper.md").read_text())

    def test_a_word_document_is_imported(self):
        # The article, read from LaTeX and written as Word, then opened as a Word file.
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        shutil.copytree(ROOT / "examples" / "latex-article", Path(tmp.name) / "article")
        driver = decker_app.Driver(str(Path(tmp.name) / "article" / "article.tex"))
        p = decker_app.Paper(APP)
        p.s.wait("return !!document.querySelector('.dialog.imported')")
        docx = Path(tmp.name) / "article.docx"
        p.s.call("paper_export", {"kind": "docx", "path": str(docx)})
        p.s.quit()
        driver.close()
        driver = decker_app.Driver(str(docx))
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP)
        self.addCleanup(p.s.quit)
        p.s.wait("return !!document.querySelector('.dialog.imported')")
        report = p.s.js("return document.querySelector('.dialog.imported').innerText")
        self.assertIn("Imported from Word", report)
        self.assertIn(str(Path(tmp.name) / "article"), report)
        p.button("Close")
        p.settle()
        view = p.view()
        self.assertEqual(view["meta"]["title"], "Waves in a stratified fluid: an example")
        self.assertEqual(view["errors"], [])
        kinds = [b["kind"] for b in p.blocks()]
        for kind in ("heading", "equation", "list_item", "figure", "table"):
            self.assertIn(kind, kinds)
        p.button("File")
        self.assertTrue(p.s.js("return [...document.querySelectorAll('.context-menu.file button')].some(b => b.innerText === 'Import Word…')"))
        p.button("File")

    def test_a_markdown_document_is_imported(self):
        # The article, read from LaTeX and written for pandoc, then imported from its Markdown.
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        shutil.copytree(ROOT / "examples" / "latex-article", Path(tmp.name) / "article")
        driver = decker_app.Driver(str(Path(tmp.name) / "article" / "article.tex"))
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP)
        self.addCleanup(p.s.quit)
        p.s.wait("return !!document.querySelector('.dialog.imported')")
        p.button("Close")
        p.settle()
        pandoc = Path(tmp.name) / "pandoc"
        p.s.call("paper_export", {"kind": "pandoc", "path": str(pandoc)})
        folder = Path(tmp.name) / "from-markdown"
        p.s.call("paper_import", {"source": str(pandoc / "paper.md"), "folder": str(folder)})
        p.settle()
        view = p.view()
        self.assertEqual(view["meta"]["title"], "Waves in a stratified fluid: an example")
        self.assertEqual(view["errors"], [])
        kinds = [b["kind"] for b in p.blocks()]
        for kind in ("heading", "equation", "list_item", "figure", "table"):
            self.assertIn(kind, kinds)
        self.assertEqual([o["text"] for o in view["outline"]][:2], ["Introduction", "Method"])
        self.assertTrue((folder / "paper.md").is_file() and (folder / "assets" / "tank.png").is_file())
        self.assertEqual(p.s.call("paper_import_report")["kind"], "markdown")
        p.button("File")
        self.assertTrue(p.s.js("return [...document.querySelectorAll('.context-menu.file button')].some(b => b.innerText === 'Import Markdown…')"))
        p.button("File")


    def test_a_typst_document_is_imported(self):
        # The article, read from LaTeX and exported as a Typst project, then imported from its main.typ.
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        shutil.copytree(ROOT / "examples" / "latex-article", Path(tmp.name) / "article")
        driver = decker_app.Driver(str(Path(tmp.name) / "article" / "article.tex"))
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP)
        self.addCleanup(p.s.quit)
        p.s.wait("return !!document.querySelector('.dialog.imported')")
        p.button("Close")
        p.settle()
        before = p.view()
        project = Path(tmp.name) / "typst"
        p.s.call("paper_export", {"kind": "typst", "path": str(project)})
        folder = Path(tmp.name) / "from-typst"
        p.s.call("paper_import", {"source": str(project / "main.typ"), "folder": str(folder)})
        p.settle()
        view = p.view()
        self.assertEqual(view["errors"], [])
        for key in ("title", "date", "abstract", "keywords"):
            self.assertEqual(view["meta"].get(key), before["meta"].get(key), key)
        self.assertEqual([b["kind"] for b in view["blocks"]], [b["kind"] for b in before["blocks"]])
        self.assertEqual([o["text"] for o in view["outline"]], [o["text"] for o in before["outline"]])
        self.assertEqual(len(view["pages"]), len(before["pages"]))
        self.assertTrue((folder / "assets" / "tank.png").is_file())
        self.assertEqual(p.s.call("paper_import_report")["kind"], "typst")
        p.button("File")
        self.assertTrue(p.s.js("return [...document.querySelectorAll('.context-menu.file button')].some(b => b.innerText === 'Import Typst…')"))
        p.button("File")


class FromTheDeckEditor(unittest.TestCase):
    def test_a_new_document_and_back(self):
        driver = decker_app.Driver(os.devnull)
        self.addCleanup(driver.close)
        p = decker_app.Paper(APP, wait=".empty")
        self.addCleanup(p.s.quit)
        p.button("New document")
        p.s.wait("return !!document.querySelector('.page')")
        p.settle()
        blocks = p.blocks()
        self.assertEqual([b["kind"] for b in blocks], ["heading", "paragraph"])
        # The caret is in the first block: typing goes there.
        p.type("My ")
        self.assertTrue(p.view()["dirty"])
        self.assertEqual(p.view()["outline"][0]["text"], "My Introduction")
        # Closing asks about the unsaved changes, then shows the start screen.
        p.button("File")
        p.button("Close document")
        p.button("Don't save")
        p.s.wait("return !!document.querySelector('.empty')")
        self.assertFalse(p.view()["open"])


if __name__ == "__main__":
    unittest.main()
