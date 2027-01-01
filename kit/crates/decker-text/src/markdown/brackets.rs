//! Reading what is written with brackets: links, spans with attributes, citations.
//!
//! A `[` says nothing until its `]` is found, and what comes after it decides: `(` a link, `{` a
//! span, anything else a citation if the inside holds a cited name, or else a plain bracket.
//! [`Reader::bracket`] makes this choice. Finding the `]` ([`Reader::matching`]) must step over what
//! hides one: a backslash, code, a formula, a name in braces, the attributes of a span and the address of a link.

use crate::inline::{Acronym, AcronymForm, Change, Citation, CitationForm, CitationItem};
use crate::inline::{IndexMark, InlineKind, Reference, ReferenceForm, Revision};
use crate::paint::Paint;
use crate::style::{CharStyle, Color};

use super::atoms::INDEX_LEVELS;
use super::attrs::Attrs;
use super::keys;
use super::read::{Reader, Scope};

/// The highlight of `{.mark}`, which names no color: a highlighter's yellow.
const MARK: Color = Color { red: 0xff, green: 0xff, blue: 0x00 };

/// The classes that say what a name in a span prints.
const ATOM_CLASSES: [&str; 9] = ["page", "with-page", "parens", "word", "title", "short", "long", "plural", "cite"];
/// The classes and the names a span may have.
const KNOWN: [&str; 17] = [
    "underline",
    "smallcaps",
    "code",
    "strike",
    "mark",
    "color",
    "highlight",
    "style",
    "lang",
    "insertion",
    "deletion",
    "author",
    "date",
    "comment",
    "id",
    "index",
    "entry",
];

/// The unknown attributes of a span inside another: those of both.
fn both(outer: Option<String>, inner: Option<String>) -> Option<String> {
    let (Some(outer), Some(inner)) = (&outer, &inner) else { return outer.or(inner) };
    let mut all = Attrs::parse(outer);
    all.add(inner);
    Some(all.inside())
}

impl Reader<'_> {
    /// An opening bracket at `at`. With its closing bracket it is, by what follows: a link
    /// `[…](target)`, a span `[…]{attributes}`, or a citation `[@key]` when its inside
    /// cites. Anything else is a bracket, and its inside is read next as ordinary text.
    pub(super) fn bracket(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        if scope.is_deepest() {
            return self.literal(scope, "[", at + 1);
        }
        let Some(close) = self.matching(at, end) else { return self.literal(scope, "[", at + 1) };
        match self.chars.get(close + 1).filter(|_| close + 1 < end) {
            Some('(') => {
                if let Some(paren) = self.closing_paren(close + 1, end) {
                    let target = self.unescaped(close + 2, paren);
                    scope.flush();
                    let style = CharStyle { link: Some(target), ..scope.style() };
                    let inside = Scope::new(&style, &scope.revision, &scope.comments).inside(scope);
                    scope.out.extend(self.parse(at + 1, close, &inside));
                    return paren + 1;
                }
            }
            Some('{') => {
                if let Some(brace) = self.closing_brace(close + 1, end) {
                    let attrs = Attrs::read(&self.chars[close + 2..brace]);
                    self.span(scope, at + 1, close, &attrs);
                    return brace + 1;
                }
            }
            _ => {}
        }
        // Neither a link nor a span, or one left unfinished: a citation if it cites.
        if let Some(kind) = self.citation(at + 1, close) {
            scope.atom(kind);
            return close + 1;
        }
        self.literal(scope, "[", at + 1)
    }

    /// A span: the characters from `start` to `close` with attributes. By its classes it
    /// is an atom written as a span (an index mark, a page reference, a form of an
    /// acronym), or text with a tracked change, a style, or both.
    fn span(&self, scope: &mut Scope, start: usize, close: usize, attrs: &Attrs) {
        scope.flush();
        if let Some(kind) = self.named_span(start, close, attrs) {
            scope.atom(kind);
            let unread = attrs.others(&ATOM_CLASSES);
            if let Some(last) = scope.out.last_mut().filter(|_| unread.is_some()) {
                last.unread = both(last.unread.take(), unread);
            }
            return;
        }
        let revision = revision_of(attrs).or_else(|| scope.revision.clone());
        let mut comments = scope.comments.clone();
        // `{.comment id="3"}`: the inside is the passage of comment 3.
        if let Some(id) = attrs.get("id").filter(|_| attrs.has("comment")).and_then(|id| id.parse().ok()) {
            comments.push(id);
            comments.sort_unstable();
            comments.dedup();
        }
        let inside = Scope::new(&styled(scope.style(), attrs), &revision, &comments).inside(scope);
        scope.out.extend(self.parse(start, close, &inside));
        if attrs.has("index") {
            // `[]{.index entry="tide!spring"}`; with no entry given, the words of the span
            // are the entry, which is how one marks a word that is in the text.
            let words = self.unescaped(start, close);
            let entry = attrs.get("entry").unwrap_or(&words);
            let levels = entry.split(INDEX_LEVELS).map(|level| level.trim().to_string()).collect();
            scope.atom(InlineKind::IndexMark(IndexMark { entry: levels }));
        }
    }

    /// The atom a span stands for when its inside is exactly `@name` and its class says
    /// what to print of it: `[@fig:tank]{.page}`, `[@dns]{.long}`.
    fn named_span(&self, start: usize, close: usize, attrs: &Attrs) -> Option<InlineKind> {
        if attrs.has("cite") {
            return self.said_to_cite(start, close).map(InlineKind::Citation);
        }
        if self.chars.get(start) != Some(&'@') {
            return None;
        }
        let form = ReferenceForm::ALL.into_iter().find(|(_, class)| !class.is_empty() && attrs.has(class));
        let form = form.map(|(form, _)| form);
        let (name, after) = keys::read_name(&self.chars, start + 1, close)?;
        if after != close {
            return self.labels(&self.entries(start, close)?, form?);
        }
        // "short" is a form of an acronym too: the name says which it is.
        let is_label =
            form != Some(ReferenceForm::Short) || matches!(self.named(&name, false), Some(InlineKind::Reference(_)));
        if let Some(form) = form.filter(|_| is_label) {
            return Some(InlineKind::Reference(Reference::to(name, form)));
        }
        let forms = [("short", AcronymForm::Short), ("long", AcronymForm::Long), ("plural", AcronymForm::Plural)];
        let (_, form) = forms.into_iter().find(|(class, _)| attrs.has(class))?;
        Some(InlineKind::Acronym(Acronym { key: name, form }))
    }

    /// The citation inside a span that says it is one, `{.cite}`, whatever its key looks like: `[@eq:0]`, or
    /// `@eq:0` and `@eq:0 [p. 3]` in the sentence.
    fn said_to_cite(&self, start: usize, close: usize) -> Option<Citation> {
        if self.chars.get(start) == Some(&'[') {
            return self.entries(start + 1, close - 1).filter(|_| self.matching(start, close) == Some(close - 1));
        }
        let (key, after) = keys::read_name(&self.chars, start + 1, close).filter(|_| self.cites_at(start, close))?;
        let locator = if after == close {
            String::new()
        } else {
            let opens = self.starts_with(after, close, " [");
            let end = if opens { self.matching(after + 1, close) } else { None };
            end.filter(|end| end + 1 == close)?;
            self.unescaped(after + 2, close - 1).trim().to_string()
        };
        Some(Citation {
            items: vec![CitationItem { key, prefix: String::new(), locator }],
            form: CitationForm::Narrative,
        })
    }

    /// The citation written between `start` and `close`, the inside of a bracket:
    /// `see @key, p. 3; @other`. `None` when a part between semicolons cites nothing, in
    /// which case the bracket is ordinary text.
    ///
    /// A single name that is a label or an acronym of the document is that, not an entry.
    fn citation(&self, start: usize, close: usize) -> Option<InlineKind> {
        let citation = self.entries(start, close)?;
        if let [item] = citation.items.as_slice() {
            if item.prefix.is_empty() && item.locator.is_empty() {
                if let Some(kind) = self.named(&item.key, citation.form == CitationForm::YearOnly) {
                    return Some(kind);
                }
            }
        }
        let minus = citation.form == CitationForm::YearOnly;
        if let Some(InlineKind::Reference(first)) = citation.items.first().and_then(|item| self.named(&item.key, minus))
        {
            if let Some(kind) = self.labels(&citation, first.form) {
                return Some(kind);
            }
        }
        Some(InlineKind::Citation(citation))
    }

    /// The reference to several things that is written as a citation of several entries; `None` when words come with
    /// one of them, which only a citation has.
    fn labels(&self, citation: &Citation, form: ReferenceForm) -> Option<InlineKind> {
        let is_plain = citation.items.iter().all(|item| item.prefix.is_empty() && item.locator.is_empty());
        let mut labels = citation.items.iter().filter(|_| is_plain).map(|item| item.key.clone());
        let label = labels.next()?;
        Some(InlineKind::Reference(Reference { label, more: labels.collect(), form }))
    }

    /// The entries cited between `start` and `close`, as [`Reader::citation`] takes them, whatever their keys look
    /// like.
    fn entries(&self, start: usize, close: usize) -> Option<Citation> {
        let mut items = Vec::new();
        let mut without_author = false;
        let mut part_start = start;
        // Each part ends at a semicolon, the last at the closing bracket.
        for at in start..=close {
            let ends = at == close || (self.chars[at] == ';' && self.before(at) != Some('\\'));
            if !ends {
                continue;
            }
            let cite = (part_start..at).find(|place| self.cites_at(*place, at))?;
            let (key, after) = keys::read_name(&self.chars, cite + 1, at)?;
            let minus = cite > part_start && self.chars[cite - 1] == '-';
            without_author |= minus;
            let prefix = self.unescaped(part_start, cite - usize::from(minus)).trim().to_string();
            // What follows the key is the locator, after the comma that usually separates them.
            let rest = self.unescaped(after, at);
            let locator = rest.trim_start().strip_prefix(',').unwrap_or(&rest).trim().to_string();
            items.push(CitationItem { key, prefix, locator });
            part_start = at + 1;
        }
        let form = if without_author { CitationForm::YearOnly } else { CitationForm::Parenthetical };
        Some(Citation { items, form })
    }

    /// Whether a name is cited at `at`: an `@` that is not after a backslash, a letter or
    /// a digit, followed by a name that ends before `end`.
    fn cites_at(&self, at: usize, end: usize) -> bool {
        let free = !self.before(at).is_some_and(|c| c == '\\' || c.is_alphanumeric());
        self.chars[at] == '@' && free && keys::read_name(&self.chars, at + 1, end).is_some()
    }

    /// Whether a name is cited anywhere between `start` and `end`.
    pub(super) fn cites(&self, start: usize, end: usize) -> bool {
        (start..end).any(|at| self.cites_at(at, end))
    }

    /// Whether the bracket closed at `close` is followed by `(` or `{`: a link or a span.
    pub(super) fn is_marked(&self, close: usize, end: usize) -> bool {
        close + 1 < end && matches!(self.chars[close + 1], '(' | '{')
    }

    /// The characters from `start` to `end` with their backslashes taken away: `\]` is
    /// `]`.
    pub(super) fn unescaped(&self, start: usize, end: usize) -> String {
        let mut text = String::new();
        let mut at = start;
        while at < end {
            if self.chars[at] == '\\' && at + 1 < end {
                at += 1;
            }
            text.push(self.chars[at]);
            at += 1;
        }
        text
    }

    /// The bracket that closes the one opened at `open`, counting the brackets opened and
    /// closed in between and stepping over what may hold brackets that do not count: a
    /// character after a backslash, code, a formula, a name in braces, and what follows the
    /// closing bracket of a link or a span (`style="Key ["`).
    ///
    /// Going through the text once tells where every bracket met on the way closes: it is kept,
    /// or a text of nothing but opening brackets would be gone through once for each.
    pub(super) fn matching(&self, open: usize, end: usize) -> Option<usize> {
        if let Some(known) = self.closers.borrow().get(&(open, end)) {
            return *known;
        }
        let mut closers = self.closers.borrow_mut();
        let mut opened = Vec::new();
        let mut at = open;
        while at < end {
            match self.chars[at] {
                '\\' => at += 1,
                '`' => at = self.after_code(at, end) - 1,
                '$' => at = self.closing_dollar(at, end).unwrap_or(at),
                // A name in braces, `@{…}`, may hold any character.
                '@' if self.starts_with(at, end, "@{") && !self.before(at).is_some_and(char::is_alphanumeric) => {
                    at = self.after_braced_name(at, end) - 1;
                }
                '[' => opened.push(at),
                ']' => {
                    if let Some(start) = opened.pop() {
                        closers.insert((start, end), Some(at));
                    }
                    if opened.is_empty() {
                        return Some(at);
                    }
                    let after = match self.chars.get(at + 1).filter(|_| at + 1 < end) {
                        Some('(') => self.closing_paren(at + 1, end),
                        Some('{') => self.closing_brace(at + 1, end),
                        _ => None,
                    };
                    at = after.unwrap_or(at);
                }
                _ => {}
            }
            at += 1;
        }
        closers.extend(opened.into_iter().map(|start| ((start, end), None)));
        None
    }

    /// The parenthesis that closes the address opened at `open`. An address is no text: only a backslash
    /// and the parentheses mean something in it, and `$` or `[` are signs like any other.
    fn closing_paren(&self, open: usize, end: usize) -> Option<usize> {
        if let Some(known) = self.parens.borrow().get(&(open, end)) {
            return *known;
        }
        let mut parens = self.parens.borrow_mut();
        let mut opened = Vec::new();
        let mut at = open;
        while at < end {
            match self.chars[at] {
                '\\' => at += 1,
                '(' => opened.push(at),
                ')' => {
                    if let Some(start) = opened.pop() {
                        parens.insert((start, end), Some(at));
                    }
                    if opened.is_empty() {
                        return Some(at);
                    }
                }
                _ => {}
            }
            at += 1;
        }
        parens.extend(opened.into_iter().map(|start| ((start, end), None)));
        None
    }

    /// The place after the name in braces that starts with the `@` at `at`; after the `@`
    /// alone when no brace closes it.
    fn after_braced_name(&self, at: usize, end: usize) -> usize {
        keys::read_name(&self.chars, at + 1, end).map_or(at + 1, |(_, after)| after)
    }

    /// The place after the code that starts with the backticks at `at`; after the
    /// backticks alone when nothing closes them.
    fn after_code(&self, at: usize, end: usize) -> usize {
        let ticks = self.run_length(at, end);
        let mut close = at + ticks;
        while close < end {
            let length = if self.chars[close] == '`' { self.run_length(close, end) } else { 0 };
            if length == ticks {
                return close + ticks;
            }
            close += length.max(1);
        }
        at + ticks
    }

    /// The brace that closes the attributes opened at `open`: the first one outside
    /// quotes.
    fn closing_brace(&self, open: usize, end: usize) -> Option<usize> {
        if self.none_ahead('}', open, end) {
            return None;
        }
        let mut in_quotes = false;
        // Whether a brace was met that does not count here.
        let mut any = false;
        let mut at = open + 1;
        while at < end {
            match self.chars[at] {
                '\\' if in_quotes => {
                    at += 1;
                    any |= self.chars.get(at) == Some(&'}');
                }
                '"' => in_quotes = !in_quotes,
                '}' if !in_quotes => return Some(at),
                '}' => any = true,
                _ => {}
            }
            at += 1;
        }
        // One between quotes may close attributes opened further on.
        if !any {
            self.note_none_ahead('}', open, end);
        }
        None
    }
}

/// The tracked change that attributes record: `{.insertion author="Ana" date="…"}`.
fn revision_of(attrs: &Attrs) -> Option<Revision> {
    let change = if attrs.has("insertion") {
        Change::Inserted
    } else if attrs.has("deletion") {
        Change::Deleted
    } else {
        return None;
    };
    let value = |name: &str| attrs.get(name).unwrap_or_default().to_string();
    Some(Revision { change, author: value("author"), date: value("date") })
}

/// A style with what attributes add to it.
fn styled(mut style: CharStyle, attrs: &Attrs) -> CharStyle {
    style.underline |= attrs.has("underline");
    style.small_caps |= attrs.has("smallcaps");
    style.code |= attrs.has("code");
    style.strike |= attrs.has("strike");
    if attrs.has("mark") {
        style.highlight = Some(MARK.into());
    }
    let mut unread = attrs.clone();
    unread.pairs.retain(|(name, value)| {
        // A color that cannot be read is kept as one more thing decker does not know.
        !KNOWN.contains(&name.as_str())
            || (matches!(name.as_str(), "color" | "highlight") && Paint::parse(value).is_none())
    });
    unread.classes.retain(|class| !KNOWN.contains(&class.as_str()));
    if !unread.is_empty() {
        style.unread = both(style.unread, Some(unread.inside()));
    }
    // `and_then` goes on with the value if there is one: here, reads it as a color.
    if let Some(color) = attrs.get("color").and_then(Paint::parse) {
        style.color = Some(color);
    }
    if let Some(color) = attrs.get("highlight").and_then(Paint::parse) {
        style.highlight = Some(color);
    }
    if let Some(name) = attrs.get("style") {
        style.named = Some(name.to_string());
    }
    if let Some(tag) = attrs.get("lang") {
        style.language = Some(tag.to_string());
    }
    style
}
