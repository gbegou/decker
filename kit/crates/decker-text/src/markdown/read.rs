//! Reading inline Markdown into a text.
//!
//! The reader goes through the characters once. Signs that open and close emphasis flip a
//! switch of the current [`Scope`]; brackets are matched and their inside is read by the
//! same code, one level down (see `brackets.rs`). Nothing is ever refused: what does not
//! read as markup is kept as the characters it is.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::inline::{Acronym, AcronymForm};
use crate::inline::{Citation, CitationForm, CitationItem, Inline, InlineKind, Reference, ReferenceForm, Revision};
use crate::label_kinds::kind_of_label;
use crate::nesting::DEEPEST_TEXT;
use crate::style::{CharStyle, Script};
use crate::text::Text;

use super::atoms;
use super::keys;
use super::Names;

/// What is being read between two matching ends: the whole text, or the inside of a
/// bracket.
pub(super) struct Scope {
    /// The elements read so far.
    pub out: Vec<Inline>,
    /// Characters read and not yet made into a run.
    buffer: String,
    /// The style the scope starts with: that of what is around it.
    base: CharStyle,
    /// The tracked change everything in the scope is part of.
    pub revision: Option<Revision>,
    /// The comments everything in the scope is part of the passage of.
    pub comments: Vec<u64>,
    /// How many brackets the scope is inside of.
    depth: usize,
    /// Whether `**` is open.
    bold: bool,
    /// Whether `*` is open.
    italic: bool,
    /// Whether `~~` is open.
    strike: bool,
    /// `^` or `~` is open: raised or lowered.
    script: Option<Script>,
}

impl Scope {
    /// A scope with nothing read.
    pub fn new(base: &CharStyle, revision: &Option<Revision>, comments: &[u64]) -> Scope {
        Scope {
            out: Vec::new(),
            buffer: String::new(),
            base: base.clone(),
            revision: revision.clone(),
            comments: comments.to_vec(),
            depth: 0,
            bold: false,
            italic: false,
            strike: false,
            script: None,
        }
    }

    /// The scope as one inside `outer`: what is in a bracket is one level deeper.
    #[must_use]
    pub fn inside(self, outer: &Scope) -> Scope {
        Scope { depth: outer.depth + 1, ..self }
    }

    /// Whether brackets are read no more as links, spans and notes, because there are too
    /// many around already.
    pub fn is_deepest(&self) -> bool {
        self.depth >= DEEPEST_TEXT
    }

    /// The style of the characters being read now: the base, plus what is open.
    pub fn style(&self) -> CharStyle {
        CharStyle {
            bold: self.base.bold || self.bold,
            italic: self.base.italic || self.italic,
            strike: self.base.strike || self.strike,
            script: self.script.unwrap_or(self.base.script),
            ..self.base.clone()
        }
    }

    /// Makes a run of the characters waiting. Called before anything that changes the
    /// style or adds an atom.
    pub fn flush(&mut self) {
        if !self.buffer.is_empty() {
            let run = Inline::run(&self.buffer, self.style());
            self.out.push(self.tagged(run.kind));
            self.buffer.clear();
        }
    }

    /// An element with the tracked change and the comments of the scope.
    fn tagged(&self, kind: InlineKind) -> Inline {
        // The style of a run has them already.
        let unread = self.base.unread.clone().filter(|_| !matches!(kind, InlineKind::Run(_)));
        Inline { kind, revision: self.revision.clone(), comments: self.comments.clone(), unread }
    }

    /// Adds ordinary characters.
    pub fn push(&mut self, text: &str) {
        self.buffer.push_str(text);
    }

    /// Adds an atom.
    pub fn atom(&mut self, kind: InlineKind) {
        self.flush();
        self.out.push(self.tagged(kind));
    }

    /// Adds characters with another style than the current one (code).
    fn run(&mut self, text: &str, style: CharStyle) {
        self.flush();
        self.out.push(self.tagged(Inline::run(text, style).kind));
    }
}

/// The source being read, as characters, with the names that tell `@` apart.
pub(super) struct Reader<'a> {
    /// The characters of the source. A `Vec<char>` lets the reader look at any place
    /// directly, which a `String` (stored as bytes) does not.
    pub chars: Vec<char>,
    /// The labels and acronyms of the document.
    ///
    /// `&'a Names` is a loan of the names that lasts as long as the reader (`'a` names
    /// that duration): the reader looks at them and does not copy them.
    pub names: &'a Names,
    /// Where the brackets met so far close, by their place and the end of what was read:
    /// `None` for one that never does. A `RefCell` lets the reader note it while it is only
    /// lent for looking.
    pub(super) closers: RefCell<HashMap<(usize, usize), Option<usize>>>,
    /// The same of the parentheses around the addresses of links.
    pub(super) parens: RefCell<HashMap<(usize, usize), Option<usize>>>,
    /// The first place from which a sign was looked for up to an end and not found: it is not
    /// looked for again further on, or a text full of stars would be gone through for each.
    unclosed: RefCell<HashMap<(char, usize), usize>>,
}

impl<'a> Reader<'a> {
    /// A reader of `source`, with nothing read yet.
    pub fn new(source: &str, names: &'a Names) -> Reader<'a> {
        Reader {
            chars: source.chars().collect(),
            names,
            closers: RefCell::default(),
            parens: RefCell::default(),
            unclosed: RefCell::default(),
        }
    }

    /// Reads a whole source.
    pub fn read(source: &str, names: &Names) -> Text {
        let reader = Reader::new(source, names);
        Text::from_inlines(reader.parse(0, reader.chars.len(), &Scope::new(&CharStyle::default(), &None, &[])))
    }

    /// Reads the characters from `start` to `end` as elements. `around` gives the style,
    /// the tracked change and the comments they are read in; what it has read already is
    /// not looked at.
    pub fn parse(&self, start: usize, end: usize, around: &Scope) -> Vec<Inline> {
        let mut scope = Scope::new(&around.base, &around.revision, &around.comments);
        scope.depth = around.depth;
        let mut at = start;
        while at < end {
            at = self.step(&mut scope, at, end);
        }
        scope.flush();
        scope.out
    }

    /// Reads what starts at `at` and gives the place after it.
    fn step(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        match self.chars[at] {
            '\\' => self.backslash(scope, at, end),
            // A line break in the source is a space: the file has one sentence per line.
            '\n' => self.literal(scope, " ", at + 1),
            '<' if self.starts_with(at, end, "<br>") => {
                scope.atom(InlineKind::LineBreak);
                at + 4
            }
            '`' => self.code(scope, at, end),
            '$' => self.math(scope, at, end),
            '*' => self.emphasis(scope, at, end, '*'),
            '~' => self.emphasis(scope, at, end, '~'),
            '^' => self.caret(scope, at, end),
            '[' => self.bracket(scope, at, end),
            '@' => self.name(scope, at, at + 1, end, false),
            '-' if self.chars.get(at + 1) == Some(&'@') && at + 1 < end => self.name(scope, at, at + 2, end, true),
            c => self.literal(scope, &c.to_string(), at + 1),
        }
    }

    /// Keeps characters as they are and gives the place to go on from.
    pub(super) fn literal(&self, scope: &mut Scope, text: &str, next: usize) -> usize {
        scope.push(text);
        next
    }

    /// Whether the characters at `at` are those of `text`.
    pub(super) fn starts_with(&self, at: usize, end: usize, text: &str) -> bool {
        let length = text.chars().count();
        at + length <= end && self.chars[at..at + length].iter().copied().eq(text.chars())
    }

    /// The character before a place, if any.
    pub(super) fn before(&self, at: usize) -> Option<char> {
        at.checked_sub(1).map(|place| self.chars[place])
    }

    /// A backslash: before a line end it is a line break, before punctuation or a space it
    /// makes that character ordinary, anywhere else it is a backslash.
    fn backslash(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        match self.chars.get(at + 1).filter(|_| at + 1 < end) {
            Some('\n') => {
                scope.atom(InlineKind::LineBreak);
                at + 2
            }
            Some(c) if c.is_ascii_punctuation() || *c == ' ' => self.literal(scope, &c.to_string(), at + 2),
            _ => self.literal(scope, "\\", at + 1),
        }
    }

    /// The number of times the character at `at` is repeated from there.
    pub(super) fn run_length(&self, at: usize, end: usize) -> usize {
        self.chars[at..end].iter().take_while(|c| **c == self.chars[at]).count()
    }

    /// Code between backticks: one, or several to hold a backtick. The inside is kept
    /// exactly.
    fn code(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        let ticks = self.run_length(at, end);
        let mut close = at + ticks;
        while close < end {
            if self.chars[close] == '`' {
                let length = self.run_length(close, end);
                if length == ticks {
                    let text: String = self.chars[at + ticks..close].iter().collect();
                    scope.run(&text, CharStyle { code: true, ..scope.style() });
                    return close + ticks;
                }
                close += length;
            } else {
                close += 1;
            }
        }
        self.literal(scope, &"`".repeat(ticks), at + ticks)
    }

    /// A formula between dollars. A dollar that no other closes is a dollar.
    fn math(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        match self.closing_dollar(at, end) {
            Some(close) if close > at + 1 => {
                let source: String = self.chars[at + 1..close].iter().collect();
                scope.atom(Inline::math(&atoms::math_source(&source)).kind);
                close + 1
            }
            _ => self.literal(scope, "$", at + 1),
        }
    }

    /// The dollar that closes the formula opened at `open`: the next one that is neither
    /// after a backslash nor inside a string of the formula.
    pub(super) fn closing_dollar(&self, open: usize, end: usize) -> Option<usize> {
        let mut at = open + 1;
        let mut in_string = false;
        while at < end {
            match self.chars[at] {
                '\\' => at += 1,
                '"' => in_string = !in_string,
                '$' if !in_string => return Some(at),
                _ => {}
            }
            at += 1;
        }
        None
    }

    /// Stars and tildes: `*` italic, `**` bold, `***` both; `~` lowered, `~~` struck,
    /// `~~~` both. A sign closes what is open when it follows a character that is not a
    /// space; it opens when it comes before one and a closing sign exists further on.
    /// Otherwise it is the character itself, as in `2 * 3`.
    fn emphasis(&self, scope: &mut Scope, at: usize, end: usize, sign: char) -> usize {
        let count = self.run_length(at, end);
        let after = at + count;
        let can_close = self.before(at).is_some_and(|c| !c.is_whitespace());
        let can_open = after < end && !self.chars[after].is_whitespace() && self.closes_ahead(sign, after, end);
        // What one and two signs stand for; three signs are both.
        let (single, double) = (count % 2 == 1, count >= 2);
        // Each switch flips if it can: off when it is on and the sign can close, on when
        // it is off and the sign can open.
        let flip = |on: bool, concerned: bool| {
            if !concerned {
                on
            } else if on {
                !can_close
            } else {
                can_open
            }
        };
        let lowered = scope.script == Some(Script::Subscript);
        let (first, second) = if sign == '*' { (scope.italic, scope.bold) } else { (lowered, scope.strike) };
        let (new_first, new_second) = (flip(first, single), flip(second, double));
        if count > 3 || (new_first, new_second) == (first, second) {
            // Nothing opens or closes: the signs are characters.
            return self.literal(scope, &sign.to_string().repeat(count), after);
        }
        scope.flush();
        if sign == '*' {
            (scope.italic, scope.bold) = (new_first, new_second);
        } else {
            scope.strike = new_second;
            if new_first != first {
                scope.script = new_first.then_some(Script::Subscript);
            }
        }
        after
    }

    /// Whether a sign that can close emphasis comes between `from` and `end`: the sign,
    /// not after a backslash, following a character that is not a space.
    fn closes_ahead(&self, sign: char, from: usize, end: usize) -> bool {
        if self.none_ahead(sign, from, end) {
            return false;
        }
        let mut at = from;
        while at < end {
            match self.chars[at] {
                '\\' => at += 1,
                c if c == sign && !self.chars[at - 1].is_whitespace() => return true,
                _ => {}
            }
            at += 1;
        }
        self.note_none_ahead(sign, from, end);
        false
    }

    /// Whether it is known that a sign does not come between `from` and `end`.
    pub(super) fn none_ahead(&self, sign: char, from: usize, end: usize) -> bool {
        self.unclosed.borrow().get(&(sign, end)).is_some_and(|known| *known <= from)
    }

    /// Notes that a sign does not come between `from` and `end`, see [`Reader::none_ahead`].
    pub(super) fn note_none_ahead(&self, sign: char, from: usize, end: usize) {
        self.unclosed.borrow_mut().insert((sign, end), from);
    }

    /// A caret: `^raised^` text, or a note with `^[its content]`.
    fn caret(&self, scope: &mut Scope, at: usize, end: usize) -> usize {
        let raised = scope.script == Some(Script::Superscript);
        if raised && self.before(at).is_some_and(|c| !c.is_whitespace()) {
            scope.flush();
            scope.script = None;
            return at + 1;
        }
        let next = self.chars.get(at + 1).filter(|_| at + 1 < end);
        if next == Some(&'[') && !scope.is_deepest() {
            if let Some(close) = self.matching(at + 1, end) {
                // A note starts afresh: it has neither the style nor the tracked change
                // of the text its mark stands in.
                let inside = Scope::new(&CharStyle::default(), &None, &[]).inside(scope);
                let content = self.parse(at + 2, close, &inside);
                scope.atom(Inline::note(Text::from_inlines(content)).kind);
                return close + 1;
            }
        }
        if next.is_some_and(|c| !c.is_whitespace()) && self.closes_ahead('^', at + 1, end) {
            scope.flush();
            scope.script = Some(Script::Superscript);
            return at + 1;
        }
        self.literal(scope, "^", at + 1)
    }

    /// A name after `@` (or `-@` with `minus`), written bare in the sentence. `at` is
    /// where the whole thing starts, `name_at` where the name does.
    ///
    /// After a letter or a digit, `@` is the sign of an e-mail address and nothing more.
    fn name(&self, scope: &mut Scope, at: usize, name_at: usize, end: usize, minus: bool) -> usize {
        let in_word = self.before(at).is_some_and(char::is_alphanumeric);
        let Some((name, after)) = keys::read_name(&self.chars, name_at, end).filter(|_| !in_word) else {
            return self.literal(scope, &self.chars[at].to_string(), at + 1);
        };
        if let Some(kind) = self.named(&name, minus) {
            scope.atom(kind);
            return after;
        }
        let (locator, after) = if minus { (String::new(), after) } else { self.locator(after, end) };
        let form = if minus { CitationForm::YearOnly } else { CitationForm::Narrative };
        let item = CitationItem { key: name, prefix: String::new(), locator };
        scope.atom(InlineKind::Citation(Citation { items: vec![item], form }));
        after
    }

    /// What a name is when it is not an entry of the bibliography: a cross-reference if it
    /// is a label of the document or starts as one (`fig:`: the figure may come later), an acronym if it is one of
    /// the notations.
    pub(super) fn named(&self, name: &str, minus: bool) -> Option<InlineKind> {
        if self.names.labels.contains(name) || kind_of_label(name).is_some() {
            let form = if minus { ReferenceForm::Number } else { ReferenceForm::Full };
            return Some(InlineKind::Reference(Reference { label: name.to_string(), form }));
        }
        let acronym = !minus && self.names.acronyms.contains(name);
        acronym.then(|| InlineKind::Acronym(Acronym { key: name.to_string(), form: AcronymForm::Auto }))
    }

    /// The locator that follows a citation in the sentence, `@key [p. 3]`: a bracket after
    /// one space, which is not a link, a span or another citation. Gives the locator and
    /// the place after it; an empty locator and `after` itself when there is none.
    fn locator(&self, after: usize, end: usize) -> (String, usize) {
        let opens = self.starts_with(after, end, " [");
        let close = if opens { self.matching(after + 1, end) } else { None };
        match close {
            Some(close) if !self.is_marked(close, end) && !self.cites(after + 2, close) => {
                (self.unescaped(after + 2, close).trim().to_string(), close + 1)
            }
            _ => (String::new(), after),
        }
    }
}
