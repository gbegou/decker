//! Whether a source has code that may not end.
//!
//! Typst has loops and functions, and cannot be stopped. So before a source is compiled, its syntax tree
//! is read for what each thing in it can cost at most. Code whose cost is known from reading it is
//! **plain**: decker's own calls, Typst's elements, the notations and definitions made of these. All the
//! rest is a [`Piece`] to compile in another process first (`rehearsal.rs`,
//! `docs/dev/architecture/own-code.md`): a loop, a function that is not known here, a `context`, a package,
//! and whatever a person wrote as Typst ([`marked`]).
//!
//! This is a list of what is let through: what is not on it is a piece.
//!
//! *Written for Typst 0.14. What to check at an upgrade: the kinds of nodes ([`Reader::cost`]) and the
//! functions of [`KNOWN`].*

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

use decker_science::NotationSet;
use typst::syntax::{parse, LinkedNode, Source, SyntaxKind, SyntaxNode};

/// The functions of Typst whose work is in proportion to what they are given. Not here: those that
/// repeat (`repeat`, `tiling`, `lorem`, `range`), read the document (`query`, `layout`), or read files.
const KNOWN: &[&str] = &[
    "align",
    "bibliography",
    "block",
    "box",
    "circle",
    "cite",
    "cmyk",
    "colbreak",
    "columns",
    "document",
    "ellipse",
    "emph",
    "enum",
    "figure",
    "footnote",
    "grid",
    "h",
    "heading",
    "hide",
    "highlight",
    "image",
    "label",
    "line",
    "linebreak",
    "link",
    "list",
    "lower",
    "luma",
    "metadata",
    "move",
    "oklab",
    "oklch",
    "overline",
    "pad",
    "page",
    "pagebreak",
    "par",
    "parbreak",
    "place",
    "polygon",
    "quote",
    "raw",
    "rect",
    "ref",
    "rgb",
    "rotate",
    "scale",
    "skew",
    "smallcaps",
    "smartquote",
    "square",
    "stack",
    "strike",
    "stroke",
    "strong",
    "sub",
    "super",
    "table",
    "terms",
    "text",
    "underline",
    "upper",
    "v",
];

/// The names of Typst that are values.
const VALUES: &[&str] = &[
    "aqua", "black", "blue", "bottom", "btt", "center", "eastern", "end", "fuchsia", "gray", "green", "horizon",
    "left", "lime", "ltr", "maroon", "navy", "olive", "orange", "purple", "red", "right", "rtl", "silver", "start",
    "teal", "top", "ttb", "white", "yellow",
];

/// The methods whose work is in proportion to the value they are of.
const METHODS: &[&str] = &[
    "at",
    "cell",
    "darken",
    "first",
    "footer",
    "header",
    "item",
    "join",
    "last",
    "len",
    "lighten",
    "sum",
    "transparentize",
];

/// The modules whose functions are all known: decker's templates, Typst's mathematics and symbols.
const TRUSTED: &[&str] = &["decker", "slides", "math", "sym", "emoji"];

/// The names by which code asks about the document around it, or reads what is not in it: what it does may change
/// while it does not.
const READS: &[&str] = &[
    "bibliography",
    "cbor",
    "counter",
    "csv",
    "eval",
    "here",
    "json",
    "layout",
    "locate",
    "measure",
    "outline",
    "plugin",
    "query",
    "read",
    "state",
    "std",
    "sys",
    "toml",
    "xml",
    "yaml",
];

/// The most a piece of source may come to, in nodes, once its functions are replaced by what they write.
const MOST: u64 = 200_000;

/// The most all of a source may come to, for each byte of it.
const MOST_IN_ALL: u64 = 50;

/// The largest whole number a function of Typst is given: it may be how many there are of something.
const LARGEST: f64 = 1000.0;

/// The largest length, in any unit, and the largest number given to decker's own functions.
const LONGEST: f64 = 100_000.0;

/// What [`marked`] puts before Typst that a person wrote.
const FROM: &str = "/*own*/";

/// What it puts after.
const TO: &str = "/*end*/";

/// Typst that a person wrote, as it goes in a source: it is always a piece. On lines of its own, so that a
/// heading starts a line, and a comment ends with its own.
pub(crate) fn marked(typst: &str) -> String {
    format!("{FROM}\n{typst}\n{TO}")
}

/// Something that may not end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Piece {
    /// Where it is.
    pub(crate) place: Place,
    /// A source of this piece alone, with the definitions before it.
    pub(crate) alone: String,
    /// Whether what it does may depend on more than that source: it then says nothing of the document.
    pub(crate) reads_document: bool,
}

/// Where a piece is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    /// A stretch of the main source, in bytes.
    Here(Range<usize>),
    /// A module given with the source, by its path.
    Module(String),
}

/// The pieces of a source that may not end, the modules first. None in a source that can be compiled at once.
pub(crate) fn pieces(main: &Source, modules: &[(&str, &str)]) -> Vec<Piece> {
    let mut reader = Reader::new(main.text());
    for (path, text) in in_order(modules) {
        let module = Module::read(text, &mut reader.modules);
        if !module.ends {
            let alone = format!("#import {path:?}: *\n");
            let place = Place::Module(path.to_string());
            reader.found.push(Piece { place, alone, reads_document: module.reads_document });
        }
        reader.modules.insert(path.to_string(), module);
    }
    let whole = reader.cost(&LinkedNode::new(main.root()));
    let length = main.text().len() as u64;
    if whole.own > MOST.saturating_add(length.saturating_mul(MOST_IN_ALL)) {
        let place = Place::Here(0..main.text().len());
        reader.found.push(Piece { place, alone: main.text().to_string(), reads_document: false });
    }
    reader.found
}

/// The modules, each after those it imports. Those that import one another come last, in the order given.
fn in_order<'a>(modules: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let (mut left, mut ordered) = (modules.to_vec(), Vec::new());
    while !left.is_empty() {
        let waits = |(own, text): &(&str, &str)| {
            left.iter().any(|(path, _)| {
                path != own && text.lines().any(|line| line.starts_with(&format!("#import \"{path}\"")))
            })
        };
        let (later, ready): (Vec<_>, Vec<_>) = left.iter().partition(|module| waits(module));
        if ready.is_empty() {
            ordered.extend(later);
            break;
        }
        ordered.extend(ready);
        left = later;
    }
    ordered
}

/// Whether a source surely ends, as far as can be told from reading it: for what is typeset without another process
/// to try it in, and for the fuzzing of this file.
#[doc(hidden)]
#[must_use]
pub fn surely_ends(source: &str) -> bool {
    pieces(&Source::detached(source), &[]).is_empty()
}

/// What a piece of code comes to, in nodes: `own` in any case, and `uses` times what the function
/// it is in is given.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Cost {
    /// What it is in itself.
    own: u64,
    /// How many times it has the arguments in it.
    uses: u64,
    /// Whether this is not known: it may not end.
    unsure: bool,
}

impl Cost {
    /// One node.
    const ONE: Cost = Cost { own: 1, uses: 0, unsure: false };
    /// What may not end.
    const UNSURE: Cost = Cost { own: 0, uses: 0, unsure: true };

    /// Two things one after the other.
    fn and(self, other: Cost) -> Cost {
        Cost {
            own: self.own.saturating_add(other.own),
            uses: self.uses.saturating_add(other.uses),
            unsure: self.unsure || other.unsure,
        }
    }

    /// A function of this cost, given arguments.
    fn given(self, arguments: Cost) -> Cost {
        // Arguments that are not used are worked out all the same.
        let times = self.uses.saturating_add(1);
        let own = self.own.saturating_add(times.saturating_mul(arguments.own));
        let uses = times.saturating_mul(arguments.uses);
        Cost { own, uses, unsure: self.unsure || arguments.unsure || own.max(uses) > MOST }
    }
}

/// What a name stands for.
#[derive(Debug, Clone, Copy)]
struct Meaning {
    /// What it comes to.
    cost: Cost,
    /// Whether it is a function, which is called.
    function: bool,
}

/// One block of a source, as far as it was read.
#[derive(Default)]
struct Scope {
    /// The names defined in it.
    names: HashMap<String, Meaning>,
    /// The modules that have a name of their own in it (`import "notations-blq.typ" as blq`), by that name: their paths.
    renamed: HashMap<String, String>,
    /// The source of these definitions.
    source: String,
    /// Whether one of them reads the document.
    reads_document: bool,
}

/// A module given with the source.
#[derive(Default)]
struct Module {
    /// What it defines.
    names: HashMap<String, Meaning>,
    /// The modules it gives a name to: their paths.
    renamed: HashMap<String, String>,
    /// Whether reading it ends: its functions may not, once they are called.
    ends: bool,
    /// Whether something in it reads the document.
    reads_document: bool,
}

impl Module {
    /// Reads a module that may import `others`, which are given back as they were.
    fn read(text: &str, others: &mut HashMap<String, Module>) -> Module {
        let root = parse(text);
        let mut reader = Reader::new(text);
        reader.inside = 1;
        reader.modules = std::mem::take(others);
        let (mut ends, mut reads) = (true, false);
        for node in LinkedNode::new(&root).children() {
            let of_decker = node.kind() == SyntaxKind::LetBinding && is_of_decker(node.get());
            match name_of(&node) {
                Some(name) if of_decker => {
                    // The lists print each notation of the module once.
                    let small = name == "notation-acronym" || name == "notation-in-language";
                    let own = if small { 30 } else { text.len() as u64 };
                    reader.define(name, Meaning { cost: Cost { own, uses: 2, unsure: false }, function: true });
                }
                _ => {
                    ends &= !reader.cost(&node).unsure;
                    reads |= reader.reads(&node);
                }
            }
        }
        *others = std::mem::take(&mut reader.modules);
        let Scope { names, renamed, .. } = reader.scopes.pop().unwrap_or_default();
        Module { names, renamed, ends, reads_document: reads }
    }
}

/// Whether a definition of the module of the notations is one of those decker always writes.
fn is_of_decker(node: &SyntaxNode) -> bool {
    static ALWAYS: OnceLock<Vec<String>> = OnceLock::new();
    let always = ALWAYS.get_or_init(|| {
        let root = parse(&NotationSet::default().to_typst(""));
        let lets = root.children().filter(|node| node.kind() == SyntaxKind::LetBinding);
        lets.map(|node| node.clone().into_text().to_string()).collect()
    });
    always.contains(&node.clone().into_text().to_string())
}

/// Whether what a piece of code does may depend on the document around it, or on a file. `modules` are those
/// given with the source.
fn reads_document(node: &LinkedNode<'_>, modules: &[&str]) -> bool {
    match node.kind() {
        SyntaxKind::Contextual | SyntaxKind::ModuleInclude => return true,
        SyntaxKind::ModuleImport => {
            // A package is one decker comes with, or is refused.
            let path = first(node, SyntaxKind::Str).map(|path| path.text().trim_matches('"').to_string());
            return !path.is_some_and(|path| path.starts_with("@preview/") || modules.contains(&path.as_str()));
        }
        // What it is for may be anywhere after it.
        SyntaxKind::ShowRule if first(node, SyntaxKind::SetRule).is_none() => return true,
        SyntaxKind::Ident | SyntaxKind::MathIdent => return READS.contains(&node.text().as_str()),
        SyntaxKind::Named => {
            // A function that writes numbers is given those of the document.
            let numbers = node.children().next().is_some_and(|name| name.text() == "numbering");
            let is_text = |value: LinkedNode<'_>| matches!(value.kind(), SyntaxKind::Str | SyntaxKind::None);
            if numbers && !node.children().next_back().is_some_and(is_text) {
                return true;
            }
        }
        _ => {}
    }
    node.children().any(|child| reads_document(&child, modules))
}

/// The name a `let` defines, when it is one name.
fn name_of(binding: &LinkedNode<'_>) -> Option<String> {
    let named = binding.children().find(|child| matches!(child.kind(), SyntaxKind::Ident | SyntaxKind::Closure))?;
    let ident = if named.kind() == SyntaxKind::Ident { named } else { first(&named, SyntaxKind::Ident)? };
    Some(ident.text().to_string())
}

/// The first child of a kind.
fn first<'a>(node: &LinkedNode<'a>, kind: SyntaxKind) -> Option<LinkedNode<'a>> {
    node.children().find(|child| child.kind() == kind)
}

/// The `b` of `a.b.c`.
fn first_field(node: &LinkedNode<'_>) -> Option<String> {
    let inner = first(node, SyntaxKind::FieldAccess);
    let name = || node.children().next_back().map(|name| name.text().to_string());
    inner.map_or_else(name, |inner| first_field(&inner))
}

/// Whether a piece of code only names elements: `figure.where(kind: table)`.
fn is_selector(node: &LinkedNode<'_>) -> bool {
    match node.kind() {
        SyntaxKind::Ident => {
            let name = node.text().as_str();
            KNOWN.contains(&name) || matches!(name, "math" | "equation" | "where" | "kind" | "level")
        }
        SyntaxKind::FieldAccess | SyntaxKind::FuncCall | SyntaxKind::Args | SyntaxKind::Named => {
            node.children().all(|child| is_selector(&child))
        }
        _ => node.children().len() == 0,
    }
}

/// The number written by a node, without its unit.
fn number(text: &str) -> f64 {
    let digits = text.trim_end_matches(|letter: char| letter.is_ascii_alphabetic() || letter == '%');
    // What is not read (`0xff`) counts as too large.
    text.parse().or_else(|_| digits.parse()).unwrap_or(f64::INFINITY)
}

/// Reads a source, or a module.
struct Reader<'a> {
    /// The text read.
    text: &'a str,
    /// The modules given with it, by their paths.
    modules: HashMap<String, Module>,
    /// The blocks the reading is in, the innermost last.
    scopes: Vec<Scope>,
    /// The pieces found.
    found: Vec<Piece>,
    /// How many definitions or pieces the reading is inside of: what is found there is of these.
    inside: usize,
}

impl<'a> Reader<'a> {
    /// A reader that knows no name.
    fn new(text: &'a str) -> Reader<'a> {
        Reader { text, modules: HashMap::new(), scopes: vec![Scope::default()], found: Vec::new(), inside: 0 }
    }

    /// Notes what a name means from here on.
    fn define(&mut self, name: String, meaning: Meaning) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.renamed.remove(&name);
            scope.names.insert(name, meaning);
        }
    }

    /// Notes that a name stands for a module from here on.
    fn rename(&mut self, name: String, path: String) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.remove(&name);
            scope.renamed.insert(name, path);
        }
    }

    /// The scope that says what a name means, the innermost.
    fn scope_of(&self, name: &str) -> Option<&Scope> {
        self.scopes.iter().rev().find(|scope| scope.names.contains_key(name) || scope.renamed.contains_key(name))
    }

    /// What a name means, when it was defined.
    fn meaning(&self, name: &str) -> Option<Meaning> {
        self.scope_of(name)?.names.get(name).copied()
    }

    /// What the children of a node come to, with it.
    fn children(&mut self, node: &LinkedNode<'_>) -> Cost {
        node.children().fold(Cost::ONE, |sum, child| sum.and(self.cost(&child)))
    }

    /// What the children come to, the names defined there being forgotten after.
    fn block(&mut self, node: &LinkedNode<'_>) -> Cost {
        self.scopes.push(Scope::default());
        let cost = self.children(node);
        self.scopes.pop();
        cost
    }

    /// What is written one after the other, in a text or a formula. A piece found there does not count for what
    /// is around.
    fn sequence(&mut self, node: &LinkedNode<'_>) -> Cost {
        let children: Vec<LinkedNode<'_>> = node.children().collect();
        let (mut sum, mut at) = (Cost::ONE, 0);
        while let Some(child) = children.get(at) {
            if self.inside > 0 {
                sum = sum.and(self.cost(child));
                at += 1;
                continue;
            }
            if child.text() == FROM {
                let end = children[at..].iter().position(|child| child.text() == TO);
                let end = end.map_or(children.len(), |end| at + end);
                self.own(&children[at + 1..end], false);
                at = end + 1;
                continue;
            }
            // `#` is a node of its own, before what it calls.
            let count = usize::from(child.kind() == SyntaxKind::Hash && at + 1 < children.len()) + 1;
            let code = &children[at + count - 1];
            let cost = self.cost(code);
            if cost.unsure {
                self.own(&children[at..at + count], node.kind() == SyntaxKind::Math);
            } else {
                sum = sum.and(cost);
                self.keep(&children[at..at + count]);
            }
            at += count;
        }
        sum
    }

    /// The source of some nodes that follow one another.
    fn source_of(&self, nodes: &[LinkedNode<'_>]) -> (Range<usize>, &'a str) {
        let (Some(first), Some(last)) = (nodes.first(), nodes.last()) else { return (0..0, "") };
        let range = first.range().start..last.range().end;
        (range.clone(), self.text.get(range).unwrap_or_default())
    }

    /// Keeps the source of what defines something for all that follows, to be put before each piece.
    fn keep(&mut self, nodes: &[LinkedNode<'_>]) {
        let defines = |node: &LinkedNode<'_>| {
            matches!(node.kind(), SyntaxKind::LetBinding | SyntaxKind::ModuleImport | SyntaxKind::SetRule)
                || node.kind() == SyntaxKind::ShowRule && !self.is_of_template(node)
        };
        if !nodes.iter().any(defines) {
            return;
        }
        let reads = nodes.iter().any(|node| self.reads(node));
        let source = self.source_of(nodes).1;
        if let Some(scope) = self.scopes.last_mut() {
            scope.reads_document |= reads;
            scope.source.push_str(source);
            scope.source.push('\n');
        }
    }

    /// Whether a piece of code reads the document.
    fn reads(&self, node: &LinkedNode<'_>) -> bool {
        let modules: Vec<&str> = self.modules.keys().map(String::as_str).chain(TEMPLATES).collect();
        reads_document(node, &modules)
    }

    /// Notes a piece: some nodes that follow one another.
    fn own(&mut self, nodes: &[LinkedNode<'_>], in_formula: bool) {
        let (range, source) = self.source_of(nodes);
        if source.trim().is_empty() {
            return;
        }
        let mut alone: String = self.scopes.iter().map(|scope| scope.source.as_str()).collect();
        if in_formula {
            alone.extend(["$ ", source, " $\n"]);
        } else {
            alone.extend([source, "\n"]);
        }
        let reads_document = self.scopes.iter().any(|scope| scope.reads_document)
            || self.modules.values().any(|module| module.reads_document)
            || nodes.iter().any(|node| self.reads(node));
        self.found.push(Piece { place: Place::Here(range), alone, reads_document });
        // What it defines is known after it.
        self.inside += 1;
        for node in nodes {
            self.cost(node);
        }
        self.inside -= 1;
        self.keep(nodes);
    }

    /// What a node of the syntax tree comes to.
    fn cost(&mut self, node: &LinkedNode<'_>) -> Cost {
        use SyntaxKind as Kind;
        match node.kind() {
            Kind::Markup | Kind::Math => self.sequence(node),
            Kind::ContentBlock | Kind::CodeBlock => self.block(node),
            Kind::Ident | Kind::MathIdent => self.name(node),
            Kind::Int if number(node.text()) > LARGEST => Cost::UNSURE,
            Kind::Float | Kind::Numeric if number(node.text()) > LONGEST => Cost::UNSURE,
            Kind::FieldAccess => self.field(node),
            Kind::FuncCall => self.call(node),
            Kind::LetBinding => self.binding(node),
            Kind::ModuleImport => self.import(node),
            Kind::ShowRule => self.show(node),
            Kind::SetRule => self.set(node),
            Kind::Binary => self.binary(node),
            // `kind: image`: the element is named, not called.
            Kind::Named if self.names_a_kind(node) => Cost::ONE,
            // The name is not one that is looked up.
            Kind::Named => node.children().skip(1).fold(Cost::ONE, |sum, child| sum.and(self.cost(&child))),
            Kind::Error
            | Kind::Strong
            | Kind::Emph
            | Kind::Raw
            | Kind::Ref
            | Kind::Heading
            | Kind::ListItem
            | Kind::EnumItem
            | Kind::TermItem
            | Kind::Equation
            | Kind::MathDelimited
            | Kind::MathAttach
            | Kind::MathPrimes
            | Kind::MathFrac
            | Kind::MathRoot
            | Kind::Code
            | Kind::Parenthesized
            | Kind::Array
            | Kind::Dict
            | Kind::Keyed
            | Kind::Unary
            | Kind::Args
            | Kind::Conditional => self.children(node),
            // Loops, functions without a name, and the words that go with them.
            Kind::Spread
            | Kind::Closure
            | Kind::Params
            | Kind::Contextual
            | Kind::WhileLoop
            | Kind::ForLoop
            | Kind::ModuleInclude
            | Kind::LoopBreak
            | Kind::LoopContinue
            | Kind::FuncReturn
            | Kind::Destructuring
            | Kind::DestructAssignment
            | Kind::StarEq => Cost::UNSURE,
            // The leaves: letters, signs, words of the language.
            _ if node.children().len() == 0 => Cost::ONE,
            _ => Cost::UNSURE,
        }
    }

    /// Whether an argument is the kind of a figure, said by the element it holds.
    fn names_a_kind(&self, node: &LinkedNode<'_>) -> bool {
        let mut parts = node.children().filter(|child| !child.kind().is_trivia() && child.kind() != SyntaxKind::Colon);
        let is_kind = parts.next().is_some_and(|name| name.text() == "kind");
        let is_element = |value: LinkedNode<'_>| {
            value.kind() == SyntaxKind::Ident
                && matches!(value.text().as_str(), "image" | "table" | "raw")
                && self.meaning(value.text()).is_none()
        };
        is_kind && parts.next().is_some_and(is_element)
    }

    /// A name that is not called.
    fn name(&self, node: &LinkedNode<'_>) -> Cost {
        match self.meaning(node.text()) {
            // Whoever is given a function may call it as often as it likes.
            Some(meaning) if meaning.function => Cost::UNSURE,
            Some(meaning) => meaning.cost,
            None if node.kind() == SyntaxKind::MathIdent || VALUES.contains(&node.text().as_str()) => Cost::ONE,
            None => Cost::UNSURE,
        }
    }

    /// What `a.b.c` is of: the first name, and the last.
    fn path<'n>(node: &LinkedNode<'n>) -> Option<(LinkedNode<'n>, LinkedNode<'n>)> {
        let is_name = |node: &LinkedNode<'_>| matches!(node.kind(), SyntaxKind::Ident | SyntaxKind::MathIdent);
        let last = node.children().rfind(is_name)?;
        let mut start = node.children().next()?;
        while start.kind() == SyntaxKind::FieldAccess {
            start = start.children().next()?;
        }
        is_name(&start).then_some((start, last))
    }

    /// `a.b`, when it is not called.
    fn field(&mut self, node: &LinkedNode<'_>) -> Cost {
        let Some((start, last)) = Self::path(node) else {
            // A field of a value: `(a: 1).a`.
            return node.children().next().map_or(Cost::UNSURE, |value| self.cost(&value));
        };
        if self.meaning(start.text()).is_some() {
            return self.name(&start);
        }
        match self.in_module(start.text(), last.text()) {
            Some(meaning) if meaning.function => Cost::UNSURE,
            Some(meaning) => meaning.cost,
            // In a formula, only its own functions, and all of Typst under one name.
            None if start.kind() == SyntaxKind::MathIdent && start.text() != "std" => self.name(&start),
            None if TRUSTED.contains(&start.text().as_str()) => Cost::ONE,
            None if start.text() == "std" => {
                let known = |name: &str| VALUES.contains(&name) || matches!(name, "math" | "sym" | "emoji");
                if first_field(node).is_some_and(|name| known(&name)) {
                    Cost::ONE
                } else {
                    Cost::UNSURE
                }
            }
            None => Cost::UNSURE,
        }
    }

    /// What a name means in a module named in the source: `definitions.note`. A name the module has not is
    /// one that may not end.
    fn in_module(&self, module: &str, name: &str) -> Option<Meaning> {
        let renamed = self.scope_of(module).and_then(|scope| scope.renamed.get(module));
        let module = match renamed {
            Some(path) => self.modules.get(path)?,
            None => self.modules.get(&format!("{module}.typ"))?,
        };
        Some(module.names.get(name).copied().unwrap_or(Meaning { cost: Cost::UNSURE, function: true }))
    }

    /// A call.
    fn call(&mut self, node: &LinkedNode<'_>) -> Cost {
        let Some(called) = node.children().next() else { return Cost::UNSURE };
        let (function, of_decker) = self.called(&called);
        let given = if of_decker { self.arguments_of_decker(node) } else { self.arguments(node) };
        function.given(given)
    }

    /// The arguments of a call.
    fn arguments(&mut self, node: &LinkedNode<'_>) -> Cost {
        first(node, SyntaxKind::Args).map_or(Cost::UNSURE, |given| self.children(&given))
    }

    /// The arguments of a call of decker's templates: a number may be that of a page, or a year.
    fn arguments_of_decker(&mut self, node: &LinkedNode<'_>) -> Cost {
        let Some(given) = first(node, SyntaxKind::Args) else { return Cost::UNSURE };
        let mut sum = Cost::ONE;
        for child in given.children() {
            let value = if child.kind() == SyntaxKind::Named { child.children().next_back() } else { Some(child) };
            let Some(value) = value else { continue };
            let is_number = value.kind() == SyntaxKind::Int && number(value.text()) <= LONGEST;
            sum = sum.and(if is_number { Cost::ONE } else { self.cost(&value) });
        }
        sum
    }

    /// What calling a function comes to, before its arguments, and whether it is one of decker's templates.
    fn called(&mut self, node: &LinkedNode<'_>) -> (Cost, bool) {
        let known = |known: bool| if known { Cost::ONE } else { Cost::UNSURE };
        let in_formula = |node: &LinkedNode<'_>| node.kind() == SyntaxKind::MathIdent;
        match node.kind() {
            SyntaxKind::Ident | SyntaxKind::MathIdent => match self.meaning(node.text()) {
                // In a formula, `a(x)` is a product when `a` is no function.
                Some(meaning) if meaning.function || in_formula(node) => (meaning.cost, false),
                Some(_) => (Cost::UNSURE, false),
                None => (known(in_formula(node) || KNOWN.contains(&node.text().as_str())), false),
            },
            SyntaxKind::FieldAccess => {
                let Some((start, last)) = Self::path(node) else {
                    // `counter(page).update(3)`: what it is given is read as any argument is.
                    let of = first(node, SyntaxKind::FuncCall);
                    let counts =
                        of.as_ref().and_then(|of| of.children().next()).is_some_and(|name| name.text() == "counter");
                    let updates = counts && node.children().next_back().is_some_and(|name| name.text() == "update");
                    let what = of.and_then(|of| first(&of, SyntaxKind::Args));
                    let sound =
                        updates && self.meaning("counter").is_none() && what.is_some_and(|what| is_selector(&what));
                    return (known(sound), true);
                };
                let (from, name) = (start.text().as_str(), last.text().as_str());
                if self.meaning(from).is_some() || KNOWN.contains(&from) || VALUES.contains(&from) {
                    // A method of a value, or an element of another (`table.cell`).
                    let value = if self.meaning(from).is_some() { self.name(&start) } else { Cost::ONE };
                    return (value.and(known(METHODS.contains(&name))), false);
                }
                if let Some(meaning) = self.in_module(from, name) {
                    return (if meaning.function { meaning.cost } else { Cost::UNSURE }, false);
                }
                let trusted = TRUSTED.contains(&from) || in_formula(&start) && from != "std";
                let of_typst = from == "std" && KNOWN.contains(&name);
                (known(trusted || of_typst), from == "decker" || from == "slides")
            }
            _ => (Cost::UNSURE, false),
        }
    }

    /// `let name = value`, `let name(…) = value`, `let name = (…) => value`.
    fn binding(&mut self, node: &LinkedNode<'_>) -> Cost {
        let Some(name) = name_of(node) else { return Cost::UNSURE };
        self.inside += 1;
        let defined = match first(node, SyntaxKind::Closure) {
            Some(closure) => {
                // `let f(x) = …` can call itself.
                self.define(name.clone(), Meaning { cost: Cost::UNSURE, function: true });
                // A function defined in another could use what that one is given.
                let cost = if self.scopes.len() > 1 { Cost::UNSURE } else { self.function(&closure) };
                Meaning { cost, function: true }
            }
            None => {
                let value = node.children().skip_while(|child| child.kind() != SyntaxKind::Eq).skip(1);
                Meaning { cost: value.fold(Cost::ONE, |sum, child| sum.and(self.cost(&child))), function: false }
            }
        };
        self.inside -= 1;
        self.define(name, defined);
        // A function costs nothing until it is called; a value is worked out here.
        if defined.function {
            Cost::ONE
        } else {
            defined.cost
        }
    }

    /// What a function comes to when it is called.
    fn function(&mut self, closure: &LinkedNode<'_>) -> Cost {
        let Some(given) = first(closure, SyntaxKind::Params) else { return Cost::UNSURE };
        let mut scope = Scope::default();
        let parameter = Meaning { cost: Cost { own: 0, uses: 1, unsure: false }, function: false };
        let mut cost = Cost::ONE;
        for one in given.children() {
            match one.kind() {
                SyntaxKind::Ident => {
                    scope.names.insert(one.text().to_string(), parameter);
                }
                SyntaxKind::Named => {
                    let Some(name) = first(&one, SyntaxKind::Ident) else { return Cost::UNSURE };
                    cost = cost.and(self.cost(&one));
                    scope.names.insert(name.text().to_string(), parameter);
                }
                SyntaxKind::Spread | SyntaxKind::Destructuring => return Cost::UNSURE,
                _ => {}
            }
        }
        self.scopes.push(scope);
        let body = closure.children().next_back().map_or(Cost::UNSURE, |body| self.cost(&body));
        self.scopes.pop();
        cost.and(body)
    }

    /// An import: decker's templates, and the modules given with the source.
    fn import(&mut self, node: &LinkedNode<'_>) -> Cost {
        let Some(path) = first(node, SyntaxKind::Str) else { return Cost::UNSURE };
        let path = path.text().trim_matches('"').to_string();
        let renamed = first(node, SyntaxKind::As).is_some();
        if TEMPLATES.contains(&path.as_str()) {
            let plain = first(node, SyntaxKind::Colon).is_none() && !renamed;
            return if plain && self.inside == 0 { Cost::ONE } else { Cost::UNSURE };
        }
        let Some(module) = self.modules.get(&path) else { return Cost::UNSURE };
        let names = module.names.clone();
        if first(node, SyntaxKind::Star).is_some() {
            let renamed = module.renamed.clone();
            names.into_iter().for_each(|(name, meaning)| self.define(name, meaning));
            renamed.into_iter().for_each(|(name, path)| self.rename(name, path));
            return if first(node, SyntaxKind::As).is_none() { Cost::ONE } else { Cost::UNSURE };
        }
        let Some(items) = first(node, SyntaxKind::ImportItems) else {
            // The module by its name: that of its file, or another.
            let name = first(node, SyntaxKind::Ident).map(|name| name.text().to_string());
            return match (renamed, name) {
                (false, _) => Cost::ONE,
                (true, None) => Cost::UNSURE,
                (true, Some(name)) => {
                    self.rename(name, path);
                    Cost::ONE
                }
            };
        };
        for item in items.children() {
            let mut words = Vec::new();
            idents(&item, &mut words);
            let (Some(name), Some(here)) = (words.first(), words.last()) else { continue };
            let unknown = Meaning { cost: Cost::UNSURE, function: true };
            self.define(here.clone(), names.get(name).copied().unwrap_or(unknown));
        }
        Cost::ONE
    }

    /// Whether a `show` rule applies one of decker's templates.
    fn is_of_template(&self, node: &LinkedNode<'_>) -> bool {
        let called = first(node, SyntaxKind::FuncCall).and_then(|call| call.children().next());
        let from = called.and_then(|called| Self::path(&called)).map(|(start, _)| start.text().to_string());
        from.is_some_and(|from| (from == "decker" || from == "slides") && self.meaning(&from).is_none())
    }

    /// A `show` rule: that of decker's templates, or one that only sets. One that replaces what it is
    /// for may be for what it puts there too.
    fn show(&mut self, node: &LinkedNode<'_>) -> Cost {
        let sign = [SyntaxKind::Show, SyntaxKind::Colon];
        let words = |child: &LinkedNode<'_>| !child.kind().is_trivia() && !sign.contains(&child.kind());
        let parts: Vec<_> = node.children().filter(words).collect();
        match parts.as_slice() {
            [call] if call.kind() == SyntaxKind::FuncCall && self.is_of_template(node) => {
                self.arguments_of_decker(call)
            }
            [set] if set.kind() == SyntaxKind::SetRule => self.set(set),
            [what, set] if set.kind() == SyntaxKind::SetRule => {
                let element = what.kind() == SyntaxKind::Ident && KNOWN.contains(&what.text().as_str());
                if element || what.kind() == SyntaxKind::Label {
                    self.set(set)
                } else {
                    Cost::UNSURE
                }
            }
            // The list of a chapter alone is not printed.
            [_, nothing] if nothing.kind() == SyntaxKind::None => Cost::ONE,
            _ => Cost::UNSURE,
        }
    }

    /// A `set` rule.
    fn set(&mut self, node: &LinkedNode<'_>) -> Cost {
        let words = node.children().filter(|child| !child.kind().is_trivia() && child.kind() != SyntaxKind::Set);
        let mut sum = Cost::ONE;
        for (rank, child) in words.enumerate() {
            sum = sum.and(if rank == 0 { self.called(&child).0 } else { self.cost(&child) });
        }
        sum
    }

    /// Two values and what is between. A product repeats a text or a list when one of the two is a whole number.
    fn binary(&mut self, node: &LinkedNode<'_>) -> Cost {
        let has = |kinds: &[SyntaxKind]| node.children().any(|child| kinds.contains(&child.kind()));
        let assigns = [SyntaxKind::Eq, SyntaxKind::PlusEq, SyntaxKind::HyphEq, SyntaxKind::StarEq, SyntaxKind::SlashEq];
        let repeats = has(&[SyntaxKind::Star]) && !has(&[SyntaxKind::Float, SyntaxKind::Numeric]);
        if has(&assigns) || repeats {
            Cost::UNSURE
        } else {
            self.children(node)
        }
    }
}

/// The files of decker's templates, as a source names them.
const TEMPLATES: [&str; 2] = ["decker.typ", "slides.typ"];

/// The names in a node.
fn idents(node: &LinkedNode<'_>, out: &mut Vec<String>) {
    if node.kind() == SyntaxKind::Ident {
        out.push(node.text().to_string());
    }
    node.children().for_each(|child| idents(&child, out));
}

#[cfg(test)]
#[path = "own_code/tests.rs"]
mod tests;
