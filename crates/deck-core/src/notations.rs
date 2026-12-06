//! Notations, acronyms and abbreviations, defined once and used in every
//! document: a notation has a name, a symbol and units written once per
//! format (Typst, LaTeX) and a description written once per language; an
//! acronym a short and a long form per language. Styles are templates
//! applied to symbols (vectors in bold, changed in one place); groups, a
//! tree of sections, head the lists; tags select the entries of a document.
//! Entries refer to each other with `@{name}`.
//!
//! A notation file (`notations.toml` in a deck's folder) holds them:
//!
//! ```toml
//! languages = ["en", "fr"]  # the first one is the default
//!
//! [styles.vect]
//! template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }
//!
//! [groups.symbols]
//! title = { en = "Symbols", fr = "Symboles" }
//!
//! [notations.velocity]
//! group = "symbols"
//! style = "vect"
//! symbol = 'u'
//! description = { en = "Velocity", fr = "Vitesse" }
//! units = { latex = '\si{\metre\per\second}', typst = 'm/s' }
//!
//! [acronyms.cfd]
//! short = { en = "CFD", fr = "MFN" }
//! long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }
//! ```
//!
//! Fields written per format (`symbol`, `units`, `template`) are a string,
//! the same in every format, or a table with one string per format. Fields
//! written per language (`description`, `title`, `short`, `long`) are such a
//! value in the default language, or a table with one per language.
//!
//! [`NotationSet::to_typst`] writes the Typst module a deck imports:
//! each style a function, each notation a variable (or a function of its
//! arguments), each acronym a content that expands at its first use, and
//! `notation-nomenclature()` / `notation-acronyms()` for the lists.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The notation file of a deck, in its folder.
pub const NOTATIONS_FILE: &str = "notations.toml";
/// The Typst module generated from it, importable by that name.
pub const NOTATIONS_MODULE: &str = "notations.typ";
/// The version of the file format read and written.
pub const FILE_VERSION: i64 = 1;

/// A text written once per target format.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rendered {
    #[serde(default)]
    pub latex: String,
    #[serde(default)]
    pub typst: String,
}

impl Rendered {
    /// The same text in every format.
    pub fn both(text: impl Into<String>) -> Self {
        let text = text.into();
        Self { latex: text.clone(), typst: text }
    }

    pub fn is_empty(&self) -> bool {
        self.latex.is_empty() && self.typst.is_empty()
    }

    fn references(&self) -> Vec<String> {
        let mut out = references(&self.latex);
        out.extend(references(&self.typst));
        out
    }
}

/// A text written once per language, as (language, text) in file order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Translated(pub Vec<(String, Rendered)>);

impl Translated {
    /// The text in `language`, else in `fallback`; `None` without either.
    pub fn resolve(&self, language: &str, fallback: &str) -> Option<&Rendered> {
        let get = |l: &str| self.0.iter().find(|(k, r)| k == l && !r.is_empty()).map(|(_, r)| r);
        get(language).or_else(|| get(fallback))
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, r)| r.is_empty())
    }

    fn references(&self) -> Vec<String> {
        self.0.iter().flat_map(|(_, r)| r.references()).collect()
    }
}

/// A template applied to symbols: `#1` is the symbol.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    pub template: Rendered,
    #[serde(default)]
    pub description: Translated,
}

/// A section of the lists; `key` is its path (`symbols.latin`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Group {
    pub key: String,
    #[serde(default)]
    pub title: Translated,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Notation {
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub style: String,
    /// How many arguments the symbol takes (`#1`, `#2`…): a function.
    #[serde(default)]
    pub arguments: u8,
    /// What orders it in its list, instead of its name.
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub symbol: Rendered,
    #[serde(default)]
    pub description: Translated,
    #[serde(default)]
    pub units: Rendered,
}

/// An acronym (long form at its first use, short afterwards) or an
/// abbreviation (always its short form).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Acronym {
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub short: Translated,
    pub long: Translated,
    #[serde(default)]
    pub description: Translated,
    #[serde(default)]
    pub abbreviation: bool,
}

/// What a notation file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotationSet {
    /// The languages of the descriptions; the first is the default.
    pub languages: Vec<String>,
    #[serde(default)]
    pub styles: Vec<Style>,
    /// The sections, parents before their children.
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub notations: Vec<Notation>,
    #[serde(default)]
    pub acronyms: Vec<Acronym>,
}

impl Default for NotationSet {
    fn default() -> Self {
        Self { languages: vec!["en".into()], styles: vec![], groups: vec![], notations: vec![], acronyms: vec![] }
    }
}

/// How a deck uses its notation file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NotationUse {
    /// The language of descriptions, titles and acronyms; the file's
    /// default when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// Only the entries with one of these tags (and the untagged ones);
    /// every entry when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum NotationError {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}")]
    Toml(String),
    /// One message per problem, each naming the entry and the field.
    #[error("{}", .0.join("; "))]
    Invalid(Vec<String>),
}

/// The names `text` refers to with `@{name}`, in order.
pub fn references(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(i) = rest.find("@{") {
        let after = &rest[i + 2..];
        match after.find('}') {
            Some(j) if j > 0 && after[..j].chars().all(|c| c.is_ascii_alphabetic() || c == '.') => {
                out.push(after[..j].to_string());
                rest = &after[j + 1..];
            }
            _ => rest = after,
        }
    }
    out
}

/// A valid entry or style name: two ASCII letters or more.
pub fn valid_name(name: &str) -> bool {
    let part = |p: &str| p.len() >= 2 && p.chars().all(|c| c.is_ascii_alphabetic());
    match name.split_once('.') {
        Some((prefix, rest)) => part(prefix) && part(rest),
        None => part(name),
    }
}

/// The name in one word, its prefix joined to it (`blqthickness` for
/// `blq.thickness`): the LaTeX command, and what the Typst definitions are
/// called behind their namespace.
pub fn flat_name(name: &str) -> String {
    name.replace('.', "")
}

/// The prefix of a name (`blq` for `blq.thickness`), if it has one.
pub fn namespace_of(name: &str) -> Option<&str> {
    name.split_once('.').map(|(prefix, _)| prefix)
}

/// Reads a field written per language: (owner, key, value, problems).
type ReadTranslated<'x> = dyn Fn(&str, &str, Option<&toml::Value>, &mut Vec<String>) -> Translated + 'x;

enum Item<'a> {
    Style(&'a Style),
    Notation(&'a Notation),
    Acronym(&'a Acronym),
}

impl Item<'_> {
    fn name(&self) -> &str {
        match self {
            Item::Style(s) => &s.name,
            Item::Notation(n) => &n.name,
            Item::Acronym(a) => &a.name,
        }
    }

    fn references(&self) -> Vec<String> {
        match self {
            Item::Style(s) => [s.template.references(), s.description.references()].concat(),
            Item::Notation(n) => {
                let mut out = if n.style.is_empty() { vec![] } else { vec![n.style.clone()] };
                out.extend(n.symbol.references());
                out.extend(n.description.references());
                out.extend(n.units.references());
                out
            }
            Item::Acronym(a) => [a.short.references(), a.long.references(), a.description.references()].concat(),
        }
    }

    fn takes_arguments(&self) -> bool {
        matches!(self, Item::Style(_)) || matches!(self, Item::Notation(n) if n.arguments > 0)
    }
}

impl NotationSet {
    pub fn default_language(&self) -> &str {
        self.languages.first().map(String::as_str).unwrap_or("en")
    }

    /// Styles, notations and acronyms, in that order.
    fn items(&self) -> Vec<Item<'_>> {
        let styles = self.styles.iter().map(Item::Style);
        let notations = self.notations.iter().map(Item::Notation);
        styles.chain(notations).chain(self.acronyms.iter().map(Item::Acronym)).collect()
    }

    fn item(&self, name: &str) -> Option<Item<'_>> {
        self.items().into_iter().find(|i| i.name() == name)
    }

    /// The names of the acronyms and abbreviations.
    pub fn acronym_names(&self) -> Vec<String> {
        self.acronyms.iter().map(|a| a.name.clone()).collect()
    }

    /// The tags of the entries, sorted.
    pub fn tags(&self) -> Vec<String> {
        let tags: BTreeSet<&String> =
            self.notations.iter().flat_map(|n| &n.tags).chain(self.acronyms.iter().flat_map(|a| &a.tags)).collect();
        tags.into_iter().cloned().collect()
    }

    /// What is wrong with the set, one message per problem; empty when valid.
    pub fn problems(&self) -> Vec<String> {
        let mut out = vec![];
        if self.languages.is_empty() {
            out.push("languages: at least one language is needed".to_string());
        }
        let (mut seen, mut flat) = (HashSet::new(), HashSet::new());
        for item in self.items() {
            let name = item.name();
            if !valid_name(name) {
                out.push(format!(
                    "{name:?}: a name is two letters or more, without digits or signs, with at most one prefix (blq.thickness)"
                ));
            }
            if !seen.insert(name.to_string()) {
                out.push(format!("{name:?}: the name is used twice"));
            } else if !flat.insert(flat_name(name)) {
                // LaTeX has no prefixes: \blqthickness must be one command.
                out.push(format!("{name:?}: written in one word ({}), it is another entry's name", flat_name(name)));
            }
        }
        let group_keys: HashSet<&str> = self.groups.iter().map(|g| g.key.as_str()).collect();
        for g in &self.groups {
            if let Some((parent, _)) = g.key.rsplit_once('.') {
                if !group_keys.contains(parent) {
                    out.push(format!("group {:?}: its parent {parent:?} is missing", g.key));
                }
            }
        }
        let check_translated = |out: &mut Vec<String>, owner: &str, field: &str, t: &Translated| {
            for (lang, _) in &t.0 {
                if !self.languages.contains(lang) {
                    out.push(format!("{owner}: {field} is written in {lang:?}, not a language of the file"));
                }
            }
        };
        for item in self.items() {
            let owner = format!("{:?}", item.name());
            for used in item.references() {
                if self.item(&used).is_none() {
                    out.push(format!("{owner}: refers to {used:?}, which does not exist"));
                }
            }
            let group = match &item {
                Item::Notation(n) => {
                    if n.symbol.is_empty() {
                        out.push(format!("{owner}: the symbol is missing"));
                    }
                    if !n.style.is_empty() && !self.styles.iter().any(|s| s.name == n.style) {
                        out.push(format!("{owner}: its style {:?} does not exist", n.style));
                    }
                    check_translated(&mut out, &owner, "description", &n.description);
                    &n.group
                }
                Item::Acronym(a) => {
                    if a.short.is_empty() {
                        out.push(format!("{owner}: the short form is missing"));
                    }
                    if a.long.is_empty() {
                        out.push(format!("{owner}: the long form is missing"));
                    }
                    check_translated(&mut out, &owner, "short", &a.short);
                    check_translated(&mut out, &owner, "long", &a.long);
                    &a.group
                }
                Item::Style(s) => {
                    if s.template.is_empty() {
                        out.push(format!("{owner}: the template is missing"));
                    }
                    continue;
                }
            };
            if !group.is_empty() && !group_keys.contains(group.as_str()) {
                out.push(format!("{owner}: its group {group:?} does not exist"));
            }
        }
        // Cycles: an entry that uses itself, directly or not.
        for item in self.items() {
            let mut pending = item.references();
            let mut visited = HashSet::new();
            while let Some(name) = pending.pop() {
                if name == item.name() {
                    out.push(format!("{:?}: refers to itself, directly or through other entries", item.name()));
                    break;
                }
                if visited.insert(name.clone()) {
                    if let Some(i) = self.item(&name) {
                        pending.extend(i.references());
                    }
                }
            }
        }
        out
    }

    /// The styles and entries, each after the items it uses (else in order).
    fn ordered(&self) -> Vec<Item<'_>> {
        fn visit(set: &NotationSet, name: &str, done: &mut Vec<String>, path: &mut Vec<String>) {
            if done.iter().any(|d| d == name) || path.iter().any(|p| p == name) {
                return;
            }
            let Some(item) = set.item(name) else { return };
            path.push(name.to_string());
            for used in item.references() {
                visit(set, &used, done, path);
            }
            path.pop();
            done.push(name.to_string());
        }
        let mut done = vec![];
        for item in self.items() {
            visit(self, item.name(), &mut done, &mut vec![]);
        }
        done.iter().filter_map(|n| self.item(n)).collect()
    }

    /// The set of the entries selected by `tags`: those with one of them or
    /// with no tag at all, and the entries they use. Every entry when `tags`
    /// is empty. Styles, groups and languages are kept.
    pub fn subset(&self, tags: &[String]) -> NotationSet {
        if tags.is_empty() {
            return self.clone();
        }
        let selected = |t: &[String]| t.is_empty() || t.iter().any(|x| tags.contains(x));
        let mut names: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = self
            .notations
            .iter()
            .filter(|n| selected(&n.tags))
            .map(|n| n.name.clone())
            .chain(self.acronyms.iter().filter(|a| selected(&a.tags)).map(|a| a.name.clone()))
            .collect();
        while let Some(name) = pending.pop() {
            if names.insert(name.clone()) {
                if let Some(item) = self.item(&name) {
                    pending.extend(item.references());
                }
            }
        }
        NotationSet {
            notations: self.notations.iter().filter(|n| names.contains(&n.name)).cloned().collect(),
            acronyms: self.acronyms.iter().filter(|a| names.contains(&a.name)).cloned().collect(),
            ..self.clone()
        }
    }

    // ----- Typst -----

    /// `text` (Typst) with its references `@{name}` written for Typst: the
    /// variable (`#delta`, ended by `;` when a letter follows) or, in math,
    /// the function (`norm`).
    fn expand(&self, text: &str, math: bool) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find("@{") {
            let after = &rest[i + 2..];
            let end =
                after.find('}').filter(|&j| j > 0 && after[..j].chars().all(|c| c.is_ascii_alphabetic() || c == '.'));
            let Some(j) = end else {
                out.push_str(&rest[..i + 2]);
                rest = after;
                continue;
            };
            out.push_str(&rest[..i]);
            let name = &after[..j];
            rest = &after[j + 1..];
            let flat = flat_name(name);
            if math && self.item(name).is_some_and(|it| it.takes_arguments()) {
                out.push_str(&flat);
            } else {
                out.push('#');
                out.push_str(&flat);
                // What would continue the identifier or its expression.
                if rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || "_.([-".contains(c)) {
                    out.push(';');
                }
            }
        }
        out.push_str(rest);
        out
    }

    fn symbol(&self, n: &Notation) -> String {
        let text = self.expand(&n.symbol.typst, true);
        if n.style.is_empty() {
            text
        } else {
            format!("{}({text})", flat_name(&n.style))
        }
    }

    /// The Typst files of the set, as (file name, text), the module to
    /// import first ([`NOTATIONS_MODULE`]). Without prefixed names there is
    /// that one file. With some, the definitions go to `notations-defs.typ`
    /// under their one-word names, each prefix gets a module
    /// (`notations-blq.typ`) giving them their short names, and the module
    /// to import brings both: `blq.thickness` is then the notation
    /// `blq.thickness`.
    pub fn to_typst_files(&self, language: &str) -> Vec<(String, String)> {
        let definitions = self.to_typst(language);
        let mut prefixes: Vec<String> = vec![];
        for item in self.items() {
            if let Some(p) = namespace_of(item.name()) {
                if !prefixes.iter().any(|x| x == p) {
                    prefixes.push(p.to_string());
                }
            }
        }
        if prefixes.is_empty() {
            return vec![(NOTATIONS_MODULE.to_string(), definitions)];
        }
        let stem = NOTATIONS_MODULE.trim_end_matches(".typ");
        let defs = format!("{stem}-defs.typ");
        let mut main = format!(
            "// Notations, generated by decker from {NOTATIONS_FILE}. Use: #import \"{NOTATIONS_MODULE}\": *\n// then $velocity$, or $blq.thickness$ for a notation with a prefix.\n#import \"{defs}\": *\n"
        );
        let mut files = vec![];
        for prefix in prefixes {
            let names: Vec<String> = self
                .items()
                .iter()
                .filter(|i| namespace_of(i.name()) == Some(prefix.as_str()))
                .map(|i| {
                    format!("{} as {}", flat_name(i.name()), i.name().split_once('.').map(|(_, n)| n).unwrap_or(""))
                })
                .collect();
            let file = format!("{stem}-{prefix}.typ");
            files.push((
                file.clone(),
                format!("// The notations of prefix {prefix}.\n#import \"{defs}\": {}\n", names.join(", ")),
            ));
            let _ = writeln!(main, "#import \"{file}\" as {prefix}");
        }
        let mut out = vec![(NOTATIONS_MODULE.to_string(), main), (defs, definitions)];
        out.extend(files);
        out
    }

    /// The Typst definitions of the set, in `language` (the default one when
    /// empty or unknown; a missing translation falls back on the default).
    pub fn to_typst(&self, language: &str) -> String {
        let default = self.default_language();
        let language = if self.languages.iter().any(|l| l == language) { language } else { default };
        let string = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
        let content = |t: &Translated| match t.resolve(language, default) {
            Some(r) => format!("[{}]", self.expand(&r.typst, false)),
            None => "none".to_string(),
        };
        // `#1` becomes the parameter `arg1`.
        let function = |name: &str, arguments: u8, body: &str| {
            let params: Vec<String> = (1..=arguments).map(|i| format!("arg{i}")).collect();
            let mut text = String::new();
            let mut chars = body.chars().peekable();
            while let Some(c) = chars.next() {
                match (c, chars.peek()) {
                    ('#', Some(d)) if d.is_ascii_digit() => {
                        let _ = write!(text, "#(arg{d})");
                        chars.next();
                    }
                    _ => text.push(c),
                }
            }
            // An anonymous function does not see its own name: an entry can
            // use the builtin it shadows without recursing.
            format!("#let {name} = ({}) => ${text}$", params.join(", "))
        };
        let mut out = format!(
            "// Notations in {language}, generated by decker from {NOTATIONS_FILE}: edit that file, not this one.\n// Use: #import \"{NOTATIONS_MODULE}\": *\n//   $velocity$ in math, #cfd for an acronym, and where the lists go:\n//   #notation-nomenclature() and #notation-acronyms().\n\n{HELPERS}\n// Styles, notations and acronyms\n"
        );
        for item in self.ordered() {
            let line = match item {
                Item::Style(s) => function(&flat_name(&s.name), 1, &self.expand(&s.template.typst, true)),
                Item::Notation(n) if n.arguments > 0 => function(&flat_name(&n.name), n.arguments, &self.symbol(n)),
                Item::Notation(n) => format!("#let {} = ${}$", flat_name(&n.name), self.symbol(n)),
                Item::Acronym(a) => format!(
                    "#let {} = notation-acronym({}, {}, {}, expand: {})",
                    flat_name(&a.name),
                    string(&a.name),
                    content(&a.short),
                    content(&a.long),
                    !a.abbreviation
                ),
            };
            out.push_str(&line);
            out.push('\n');
        }
        out.push_str("\n// Lists\n");
        for (name, notations) in [("notation-groups", true), ("acronym-groups", false)] {
            let _ = writeln!(out, "#let {name} = (");
            let mut roots: Vec<Option<&Group>> = vec![None];
            roots.extend(self.groups.iter().filter(|g| !g.key.contains('.')).map(Some));
            for root in roots {
                self.section(&mut out, root, notations, "  ", &string, &content);
            }
            out.push_str(")\n");
        }
        out.push('\n');
        out.push_str(LISTS);
        out
    }

    /// Writes one section of a list (and its subsections); nothing when it
    /// has no entry. Returns whether it wrote something.
    fn section(
        &self,
        out: &mut String,
        group: Option<&Group>,
        notations: bool,
        indent: &str,
        string: &dyn Fn(&str) -> String,
        content: &dyn Fn(&Translated) -> String,
    ) -> bool {
        let key = group.map(|g| g.key.as_str()).unwrap_or("");
        let sort_key =
            |sort: &str, name: &str| (if sort.is_empty() { name } else { sort }.to_lowercase(), name.to_string());
        let mut entries: Vec<((String, String), String)> = vec![];
        if notations {
            for n in self.notations.iter().filter(|n| n.group == key) {
                let mut call = flat_name(&n.name);
                if n.arguments > 0 {
                    call = format!("{call}({})", vec!["std.sym.dot.c"; n.arguments as usize].join(", "));
                }
                let units = if n.units.typst.is_empty() {
                    "none".into()
                } else {
                    format!("[{}]", self.expand(&n.units.typst, false))
                };
                entries.push((
                    sort_key(&n.sort, &n.name),
                    format!(
                        "(name: {}, symbol: {call}, description: {}, units: {units})",
                        string(&n.name),
                        content(&n.description)
                    ),
                ));
            }
        } else {
            for a in self.acronyms.iter().filter(|a| a.group == key) {
                entries.push((
                    sort_key(&a.sort, &a.name),
                    format!(
                        "(name: {}, short: {}, long: {}, description: {}, abbreviation: {})",
                        string(&a.name),
                        content(&a.short),
                        content(&a.long),
                        content(&a.description),
                        a.abbreviation
                    ),
                ));
            }
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        let mut subs = String::new();
        if let Some(g) = group {
            let prefix = format!("{}.", g.key);
            let children = self.groups.iter().filter(|c| c.key.strip_prefix(&prefix).is_some_and(|r| !r.contains('.')));
            for child in children {
                self.section(&mut subs, Some(child), notations, &format!("{indent}    "), string, content);
            }
        }
        if entries.is_empty() && subs.is_empty() {
            return false;
        }
        let (k, title) = match group {
            Some(g) => (string(&g.key), content(&g.title)),
            None => ("none".into(), "none".into()),
        };
        let _ = writeln!(out, "{indent}(\n{indent}  key: {k},\n{indent}  title: {title},\n{indent}  entries: (");
        for (_, e) in entries {
            let _ = writeln!(out, "{indent}    {e},");
        }
        let _ = writeln!(out, "{indent}  ),\n{indent}  subsections: (\n{subs}{indent}  ),\n{indent}),");
        true
    }

    // ----- the file -----

    /// Reads a notation file's text.
    pub fn from_toml(text: &str) -> Result<NotationSet, NotationError> {
        let top: toml::Table = text.parse().map_err(|e: toml::de::Error| NotationError::Toml(e.to_string()))?;
        let mut problems = vec![];
        let languages: Vec<String> = match top.get("languages") {
            Some(toml::Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
            Some(_) => {
                problems.push("languages: must be a list of language codes".to_string());
                vec![]
            }
            None => vec!["en".into()],
        };
        let default = languages.first().cloned().unwrap_or_else(|| "en".into());
        let rendered = |owner: &str, key: &str, v: &toml::Value, problems: &mut Vec<String>| -> Rendered {
            match v {
                toml::Value::String(s) => Rendered::both(s.clone()),
                toml::Value::Table(t) => {
                    let get = |f: &str| t.get(f).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    for k in t.keys().filter(|k| *k != "latex" && *k != "typst") {
                        problems.push(format!("{owner}: {key} has an unknown format {k:?} (expected latex, typst)"));
                    }
                    Rendered { latex: get("latex"), typst: get("typst") }
                }
                _ => {
                    problems.push(format!("{owner}: {key} must be a string or a table with keys latex and typst"));
                    Rendered::default()
                }
            }
        };
        let is_format = |k: &str| k == "latex" || k == "typst";
        let translated = |owner: &str, key: &str, v: Option<&toml::Value>, problems: &mut Vec<String>| -> Translated {
            match v {
                None => Translated::default(),
                Some(toml::Value::Table(t)) if !t.is_empty() && !t.keys().all(|k| is_format(k)) => {
                    if t.keys().any(|k| is_format(k)) {
                        problems.push(format!(
                            "{owner}: {key} mixes languages and formats: write {key}.<language> = {{ latex = ..., typst = ... }}"
                        ));
                        return Translated::default();
                    }
                    Translated(
                        t.iter()
                            .map(|(lang, x)| (lang.clone(), rendered(owner, &format!("{key}.{lang}"), x, problems)))
                            .collect(),
                    )
                }
                Some(v) => Translated(vec![(default.clone(), rendered(owner, key, v, problems))]),
            }
        };
        let text_of = |t: &toml::Table, key: &str| t.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let tags_of = |t: &toml::Table| -> Vec<String> {
            t.get("tags")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default()
        };
        let table = |top: &toml::Table, key: &str, problems: &mut Vec<String>| -> toml::Table {
            match top.get(key) {
                Some(toml::Value::Table(t)) => t.clone(),
                Some(_) => {
                    problems.push(format!("{key}: must be a table"));
                    toml::Table::new()
                }
                None => toml::Table::new(),
            }
        };
        // `[notations.blq.thickness]`: a table without the entry's own field
        // (`symbol`, `short`, `template`) whose values are all tables holds
        // the entries of prefix `blq`.
        let entries =
            |top: &toml::Table, key: &str, field: &str, problems: &mut Vec<String>| -> Vec<(String, toml::Value)> {
                let mut out = vec![];
                for (name, v) in table(top, key, problems) {
                    match v.as_table() {
                        Some(t) if !t.is_empty() && !t.contains_key(field) && t.values().all(|x| x.is_table()) => {
                            out.extend(t.iter().map(|(child, cv)| (format!("{name}.{child}"), cv.clone())));
                        }
                        _ => out.push((name, v)),
                    }
                }
                out
            };
        let mut set = NotationSet { languages, styles: vec![], groups: vec![], notations: vec![], acronyms: vec![] };
        for (name, v) in entries(&top, "styles", "template", &mut problems) {
            let owner = format!("style {name:?}");
            let Some(t) = v.as_table() else {
                problems.push(format!("{owner}: must be a table"));
                continue;
            };
            let template =
                t.get("template").map(|x| rendered(&owner, "template", x, &mut problems)).unwrap_or_default();
            let description = translated(&owner, "description", t.get("description"), &mut problems);
            set.styles.push(Style { name, template, description });
        }
        fn groups(
            t: &toml::Table,
            parent: &str,
            out: &mut Vec<Group>,
            problems: &mut Vec<String>,
            translated: &ReadTranslated,
        ) {
            for (name, v) in t {
                if name == "title" {
                    continue;
                }
                let key = if parent.is_empty() { name.clone() } else { format!("{parent}.{name}") };
                let Some(sub) = v.as_table() else {
                    problems.push(format!("group {key:?}: must be a table"));
                    continue;
                };
                let title = translated(&format!("group {key:?}"), "title", sub.get("title"), problems);
                out.push(Group { key: key.clone(), title });
                groups(sub, &key, out, problems, translated);
            }
        }
        groups(&table(&top, "groups", &mut problems), "", &mut set.groups, &mut problems, &translated);
        for (name, v) in entries(&top, "notations", "symbol", &mut problems) {
            let owner = format!("notation {name:?}");
            let Some(t) = v.as_table() else {
                problems.push(format!("{owner}: must be a table"));
                continue;
            };
            set.notations.push(Notation {
                group: text_of(t, "group"),
                style: text_of(t, "style"),
                arguments: t.get("arguments").and_then(|v| v.as_integer()).unwrap_or(0).clamp(0, 9) as u8,
                sort: text_of(t, "sort"),
                tags: tags_of(t),
                symbol: t.get("symbol").map(|x| rendered(&owner, "symbol", x, &mut problems)).unwrap_or_default(),
                description: translated(&owner, "description", t.get("description"), &mut problems),
                units: t.get("units").map(|x| rendered(&owner, "units", x, &mut problems)).unwrap_or_default(),
                name,
            });
        }
        for (key, abbreviation) in [("acronyms", false), ("abbreviations", true)] {
            for (name, v) in entries(&top, key, "short", &mut problems) {
                let owner = format!("{} {name:?}", if abbreviation { "abbreviation" } else { "acronym" });
                let Some(t) = v.as_table() else {
                    problems.push(format!("{owner}: must be a table"));
                    continue;
                };
                set.acronyms.push(Acronym {
                    group: text_of(t, "group"),
                    sort: text_of(t, "sort"),
                    tags: tags_of(t),
                    short: translated(&owner, "short", t.get("short"), &mut problems),
                    long: translated(&owner, "long", t.get("long"), &mut problems),
                    description: translated(&owner, "description", t.get("description"), &mut problems),
                    abbreviation,
                    name,
                });
            }
        }
        problems.extend(set.problems());
        if problems.is_empty() {
            Ok(set)
        } else {
            Err(NotationError::Invalid(problems))
        }
    }

    /// The notation file's text, in the layout such files are written by
    /// hand: a section per entry, values per format or language inline.
    pub fn to_toml(&self) -> String {
        // A literal string when it avoids escaping backslashes (LaTeX).
        fn string(s: &str) -> String {
            if (s.contains('\\') || s.contains('"')) && !s.contains('\'') && !s.contains('\n') {
                format!("'{s}'")
            } else {
                toml::Value::String(s.to_string()).to_string()
            }
        }
        fn rendered(r: &Rendered) -> String {
            if r.latex == r.typst {
                string(&r.typst)
            } else {
                format!("{{ latex = {}, typst = {} }}", string(&r.latex), string(&r.typst))
            }
        }
        let default = self.default_language();
        let translated = |t: &Translated| -> Option<String> {
            let filled: Vec<&(String, Rendered)> = t.0.iter().filter(|(_, r)| !r.is_empty()).collect();
            match filled.as_slice() {
                [] => None,
                [(lang, r)] if lang == default => Some(rendered(r)),
                _ => {
                    let parts: Vec<String> =
                        filled.iter().map(|(lang, r)| format!("{lang} = {}", rendered(r))).collect();
                    Some(format!("{{ {} }}", parts.join(", ")))
                }
            }
        };
        let list = |items: &[String]| format!("[{}]", items.iter().map(|x| string(x)).collect::<Vec<_>>().join(", "));
        let mut out = format!("version = {FILE_VERSION}\nlanguages = {}\n", list(&self.languages));
        let line = |out: &mut String, key: &str, value: Option<String>| {
            if let Some(v) = value {
                let _ = writeln!(out, "{key} = {v}");
            }
        };
        let text = |s: &str| (!s.is_empty()).then(|| string(s));
        for s in &self.styles {
            let _ = writeln!(out, "\n[styles.{}]", s.name);
            line(&mut out, "template", Some(rendered(&s.template)));
            line(&mut out, "description", translated(&s.description));
        }
        for g in &self.groups {
            let _ = writeln!(out, "\n[groups.{}]", g.key);
            line(&mut out, "title", translated(&g.title));
        }
        for n in &self.notations {
            let _ = writeln!(out, "\n[notations.{}]", n.name);
            line(&mut out, "group", text(&n.group));
            line(&mut out, "style", text(&n.style));
            line(&mut out, "arguments", (n.arguments > 0).then(|| n.arguments.to_string()));
            line(&mut out, "sort", text(&n.sort));
            line(&mut out, "tags", (!n.tags.is_empty()).then(|| list(&n.tags)));
            line(&mut out, "symbol", Some(rendered(&n.symbol)));
            line(&mut out, "description", translated(&n.description));
            line(&mut out, "units", (!n.units.is_empty()).then(|| rendered(&n.units)));
        }
        // Acronyms, then abbreviations, each kind in its table.
        for abbreviation in [false, true] {
            for a in self.acronyms.iter().filter(|a| a.abbreviation == abbreviation) {
                let _ = writeln!(out, "\n[{}.{}]", if abbreviation { "abbreviations" } else { "acronyms" }, a.name);
                line(&mut out, "group", text(&a.group));
                line(&mut out, "sort", text(&a.sort));
                line(&mut out, "tags", (!a.tags.is_empty()).then(|| list(&a.tags)));
                line(&mut out, "short", translated(&a.short));
                line(&mut out, "long", translated(&a.long));
                line(&mut out, "description", translated(&a.description));
            }
        }
        out
    }

    /// Reads the notation file of a deck folder; `None` without one.
    pub fn load(dir: &Path) -> Result<Option<NotationSet>, NotationError> {
        let path = dir.join(NOTATIONS_FILE);
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(&path).map_err(|e| NotationError::Io(path.display().to_string(), e))?;
        Self::from_toml(&text).map(Some)
    }

    /// Writes the notation file of a deck folder.
    pub fn save(&self, dir: &Path) -> Result<(), NotationError> {
        let path = dir.join(NOTATIONS_FILE);
        std::fs::write(&path, self.to_toml()).map_err(|e| NotationError::Io(path.display().to_string(), e))
    }
}

const HELPERS: &str = r#"/// Acronyms: the long form with the short one at the first use (unless `expand` is false),
/// the short form afterwards.
#let notation-acronyms-used = state("notation-acronyms-used", ())
#let notation-acronym(key, short, long, expand: true) = context {
  let first = expand and key not in notation-acronyms-used.get()
  notation-acronyms-used.update(used => if key in used { used } else { used + (key,) })
  if first [#long (#short)] else [#short]
}
"#;

const LISTS: &str = r#"/// A list of sections: a heading, then a grid with a row per entry and a row per group title.
#let notation-list(
  sections,
  row,
  title: none,
  columns: (auto, 1fr, auto),
  align: (left, left, right),
  column-gutter: 1em,
  row-gutter: 0.8em,
  section-title: title => std.text(size: 1.1em, std.strong(title)),
  subsection-title: title => std.strong(title),
) = {
  if title != none { std.heading(numbering: none, title) }
  let cells = ()
  let span(content) = std.grid.cell(colspan: columns.len(), content)
  for section in sections {
    if section.title != none { cells.push(span(section-title(section.title))) }
    for entry in section.entries { cells += row(entry) }
    for sub in section.subsections {
      cells.push(span(subsection-title(sub.title)))
      for entry in sub.entries { cells += row(entry) }
    }
  }
  std.grid(
    columns: columns,
    align: align,
    column-gutter: column-gutter,
    row-gutter: row-gutter,
    ..cells,
  )
}

/// The nomenclature: symbol, description and units of each notation, by group.
#let notation-nomenclature(title: [Nomenclature], ..options) = notation-list(
  notation-groups,
  entry => (entry.symbol, entry.description, entry.units),
  title: title,
  ..options,
)

/// The list of acronyms and abbreviations: short form, long form (and description), by group.
#let notation-acronyms(title: [Acronyms], ..options) = notation-list(
  acronym-groups,
  entry => (
    entry.short,
    if entry.description == none { entry.long } else [#entry.long: #entry.description],
    none,
  ),
  title: title,
  ..options,
)
"#;

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
version = 1
languages = ["en", "fr"]

[styles.vect]
template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }

[groups.symbols]
title = { en = "Symbols", fr = "Symboles" }

[groups.symbols.greek]
title = { en = "Greek letters", fr = "Lettres grecques" }

[notations.velocity]
group = "symbols"
style = "vect"
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }
units = { latex = '\si{\metre\per\second}', typst = 'm/s' }

[notations.redelta]
group = "symbols"
sort = "re delta"
symbol = { latex = '\mathit{Re}_{@{blthickness}}', typst = 'italic("Re")_(@{blthickness})' }
description = "Reynolds number based on @{blthickness}"

[notations.blthickness]
group = "symbols.greek"
symbol = { latex = '\delta', typst = 'delta' }
description = { en = "Boundary-layer thickness", fr = "Épaisseur de couche limite" }

[notations.norm]
arguments = 1
symbol = { latex = '\left\lVert #1 \right\rVert', typst = 'lr(|| #1 ||)' }

[acronyms.cfd]
tags = ["numerics"]
short = { en = "CFD", fr = "MFN" }
long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }

[abbreviations.wrt]
short = "w.r.t."
long = "with respect to"
"#;

    #[test]
    fn a_file_reads_and_writes_back() {
        let set = NotationSet::from_toml(EXAMPLE).unwrap();
        assert_eq!(set.languages, ["en", "fr"]);
        assert_eq!(set.groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["symbols", "symbols.greek"]);
        assert_eq!(set.notations[0].symbol, Rendered::both("u"));
        assert_eq!(
            set.notations[1].description.0,
            [("en".to_string(), Rendered::both("Reynolds number based on @{blthickness}"))]
        );
        assert_eq!(set.acronym_names(), ["cfd", "wrt"]);
        assert!(set.acronyms[1].abbreviation && !set.acronyms[0].abbreviation);
        let written = set.to_toml();
        assert_eq!(NotationSet::from_toml(&written).unwrap(), set, "{written}");
        assert!(
            written.contains("[styles.vect]\ntemplate = { latex = '\\boldsymbol{#1}', typst = \"bold(#1)\" }\n"),
            "{written}"
        );
        assert!(
            written.contains("[groups.symbols.greek]\ntitle = { en = \"Greek letters\", fr = \"Lettres grecques\" }\n")
        );
        assert!(written.contains("[abbreviations.wrt]\nshort = \"w.r.t.\"\n"));
    }

    /// The file of the documentation (`examples/notations.toml`) is a valid
    /// file, written back the same, and what is wrong in a file is said
    /// without losing the file.
    #[test]
    fn the_example_file_is_valid_and_mistakes_are_named() {
        let text = include_str!("../../../examples/notations.toml");
        let set = NotationSet::from_toml(text).unwrap();
        assert!(set.problems().is_empty(), "{:?}", set.problems());
        assert_eq!((set.notations.len(), set.acronyms.len(), set.styles.len(), set.groups.len()), (8, 3, 1, 7));
        assert_eq!(set.tags(), ["turbulence"]);
        let written = set.to_toml();
        let read = NotationSet::from_toml(&written).unwrap();
        assert_eq!(read, set, "{written}");
        assert_eq!(read.to_toml(), written, "written the same a second time");
        for language in ["en", "fr", ""] {
            assert!(set.to_latex(language, LatexTarget::NomenclAcro, "").is_ok());
            assert!(set.to_latex(language, LatexTarget::Glossaries, "").is_ok());
            assert!(set.to_typst(language).contains("#let velocity"));
        }
        // An unknown language is the file's first one.
        assert_eq!(set.to_typst("de"), set.to_typst("en"));
        assert_ne!(set.to_typst("fr"), set.to_typst("en"));

        // Not TOML: an error with the line; TOML of the wrong shape: each problem by name.
        let Err(NotationError::Toml(message)) = NotationSet::from_toml("[notations.speed\nsymbol = 'c'\n") else {
            panic!("not TOML")
        };
        assert!(message.contains("line 1"), "{message}");
        let wrong = "languages = 'en'\nnotations = 3\n[styles]\nvect = 'bold'\n[acronyms.cfd]\nshort = 3\nlong = { en = 'x', latex = 'y' }\n[groups]\nsymbols = 'Symbols'\n";
        let Err(NotationError::Invalid(problems)) = NotationSet::from_toml(wrong) else { panic!("invalid") };
        for part in [
            "languages: must be a list",
            "notations: must be a table",
            "style \"vect\": must be a table",
            "acronym \"cfd\": short must be a string or a table",
            "long mixes languages and formats",
            "group \"symbols\": must be a table",
        ] {
            assert!(problems.iter().any(|p| p.contains(part)), "`{part}` is not among {problems:#?}");
        }
        // Nothing, and a file of comments, are an empty set in English.
        for empty in ["", "# nothing yet\n"] {
            let set = NotationSet::from_toml(empty).unwrap();
            assert_eq!((set.languages.as_slice(), set.notations.len()), (["en".to_string()].as_slice(), 0));
        }
        // On disk: no file is no set, a broken file an error naming it, and a save reads back.
        let dir = std::env::temp_dir().join(format!("decker-notations-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(NotationSet::load(&dir).unwrap(), None);
        set.save(&dir).unwrap();
        assert_eq!(NotationSet::load(&dir).unwrap(), Some(set.clone()));
        std::fs::write(dir.join(NOTATIONS_FILE), "[notations.x1]\nsymbol = 'x'\n").unwrap();
        assert!(matches!(NotationSet::load(&dir), Err(NotationError::Invalid(_))));
        assert!(matches!(set.save(&dir.join("nothing")), Err(NotationError::Io(path, _)) if path.contains("nothing")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn typst_defines_each_item_after_what_it_uses() {
        let set = NotationSet::from_toml(EXAMPLE).unwrap();
        let typ = set.to_typst("fr");
        assert!(typ.contains("#let vect = (arg1) => $bold(#(arg1))$"));
        assert!(typ.contains("#let velocity = $vect(u)$"));
        assert!(typ.contains("#let norm = (arg1) => $lr(|| #(arg1) ||)$"));
        let (delta, re) = (typ.find("#let blthickness").unwrap(), typ.find("#let redelta").unwrap());
        assert!(delta < re, "a notation comes after the one it uses");
        assert!(typ.contains(r#"#let redelta = $italic("Re")_(#blthickness)$"#));
        assert!(typ
            .contains(r#"#let cfd = notation-acronym("cfd", [MFN], [mécanique des fluides numérique], expand: true)"#));
        assert!(typ.contains("expand: false"), "an abbreviation never expands");
        assert!(typ.contains("title: [Symboles]") && typ.contains("description: [Vitesse]"));
        assert!(
            typ.contains("description: [Reynolds number based on #blthickness]"),
            "the default language when untranslated"
        );
        assert!(typ.contains("symbol: norm(std.sym.dot.c)"));
        assert!(set.to_typst("").contains("description: [Velocity]"));
    }

    #[test]
    fn prefixed_names_are_namespaces() {
        let toml = "[styles.vect]\ntemplate = 'bold(#1)'\n[notations.speed]\nstyle = 'vect'\nsymbol = 'u'\n[notations.blq.thickness]\nsymbol = { latex = '\\delta', typst = 'delta' }\ndescription = 'Thickness'\n[notations.blq.re]\narguments = 1\nsymbol = 'R_(#1)'\n[notations.jet.thickness]\nsymbol = 'b'\n[notations.ratio]\nsymbol = '@{blq.thickness} / @{jet.thickness} + @{blq.re}(x)'\n[acronyms.blq.bl]\nshort = 'BL'\nlong = 'boundary layer'\n";
        let set = NotationSet::from_toml(toml).unwrap();
        let names: Vec<&str> = set.notations.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["speed", "blq.thickness", "blq.re", "jet.thickness", "ratio"]);
        assert_eq!(set.acronyms[0].name, "blq.bl");
        assert_eq!(NotationSet::from_toml(&set.to_toml()).unwrap(), set, "{}", set.to_toml());
        assert!(set.to_toml().contains("[notations.blq.thickness]"));

        let files = set.to_typst_files("");
        let get = |name: &str| {
            files.iter().find(|(n, _)| n == name).map(|(_, t)| t.as_str()).unwrap_or_else(|| panic!("{name}"))
        };
        assert_eq!(files[0].0, NOTATIONS_MODULE);
        assert!(get("notations.typ").contains("#import \"notations-defs.typ\": *\n#import \"notations-blq.typ\" as blq\n#import \"notations-jet.typ\" as jet"));
        assert!(get("notations-blq.typ").contains("blqthickness as thickness, blqre as re, blqbl as bl"));
        let defs = get("notations-defs.typ");
        assert!(defs.contains("#let blqthickness = $delta$") && defs.contains("#let blqre = (arg1) => $R_(#(arg1))$"));
        assert!(defs.contains("#let ratio = $#blqthickness / #jetthickness + blqre(x)$"), "{defs}");

        let tex = set.to_latex("", LatexTarget::NomenclAcro, "").unwrap();
        assert!(tex.contains(r"\newcommand{\blqthickness}{\ensuremath{\delta}}"), "{tex}");
        assert!(tex.contains(r"\newcommand{\ratio}{\ensuremath{{\blqthickness} / {\jetthickness} + \blqre(x)}}"));
        assert!(tex.contains(r"\DeclareAcronym{blqbl}"));

        // Without prefixes: one file, as before.
        assert_eq!(NotationSet::from_toml("[notations.speed]\nsymbol = 'u'\n").unwrap().to_typst_files("").len(), 1);
        // In one word the names must still differ.
        let clash =
            NotationSet::from_toml("[notations.blqre]\nsymbol = 'x'\n[notations.blq.re]\nsymbol = 'y'\n").unwrap_err();
        assert!(clash.to_string().contains("written in one word (blqre)"), "{clash}");
    }

    #[test]
    fn problems_name_the_entry() {
        let bad = "[notations.x1]\nsymbol = 'x'\n[notations.speed]\nsymbol = '@{nothing}'\ngroup = 'none'\n[notations.aa]\nsymbol='@{bb}'\n[notations.bb]\nsymbol='@{aa}'\n";
        let Err(NotationError::Invalid(problems)) = NotationSet::from_toml(bad) else { panic!("invalid") };
        let has = |s: &str| problems.iter().any(|p| p.contains(s));
        assert!(has("\"x1\": a name is two letters or more"), "{problems:?}");
        assert!(has("refers to \"nothing\"") && has("its group \"none\" does not exist"));
        assert!(has("refers to itself"));
    }

    #[test]
    fn tags_select_entries_and_what_they_use() {
        let mut set = NotationSet::from_toml(EXAMPLE).unwrap();
        set.notations[1].tags = vec!["thesis".into()]; // redelta, which uses blthickness
        set.notations[0].tags = vec!["other".into()];
        let sub = set.subset(&["thesis".to_string()]);
        let names: Vec<&str> = sub.notations.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["redelta", "blthickness", "norm"], "tagged, used, and untagged entries");
        assert_eq!(sub.acronym_names(), ["wrt"]);
        assert_eq!(set.tags(), ["numerics", "other", "thesis"]);
    }
}

/// A style, a notation or an acronym, for editing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Style(Style),
    Notation(Notation),
    Acronym(Acronym),
}

impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Entry::Style(s) => &s.name,
            Entry::Notation(n) => &n.name,
            Entry::Acronym(a) => &a.name,
        }
    }
}

fn rename_in(text: &mut String, old: &str, new: &str) {
    *text = text.replace(&format!("@{{{old}}}"), &format!("@{{{new}}}"));
}

fn rename_rendered(r: &mut Rendered, old: &str, new: &str) {
    rename_in(&mut r.latex, old, new);
    rename_in(&mut r.typst, old, new);
}

fn rename_translated(t: &mut Translated, old: &str, new: &str) {
    for (_, r) in &mut t.0 {
        rename_rendered(r, old, new);
    }
}

// Editing: every operation leaves the set valid, or changes nothing and
// says what is wrong.
impl NotationSet {
    /// Runs `edit` on a copy, kept when the result is valid.
    fn edited(&mut self, edit: impl FnOnce(&mut NotationSet) -> Result<(), String>) -> Result<(), String> {
        let mut next = self.clone();
        edit(&mut next)?;
        let problems = next.problems();
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        *self = next;
        Ok(())
    }

    /// The names of the entries and styles that use `name`.
    pub fn users(&self, name: &str) -> Vec<String> {
        self.items()
            .into_iter()
            .filter(|i| i.name() != name && i.references().iter().any(|r| r == name))
            .map(|i| i.name().to_string())
            .collect()
    }

    /// Renames `old` everywhere it is referred to (`@{old}`, a style's users).
    fn rename_references(&mut self, old: &str, new: &str) {
        for s in &mut self.styles {
            rename_rendered(&mut s.template, old, new);
            rename_translated(&mut s.description, old, new);
        }
        for n in &mut self.notations {
            if n.style == old {
                n.style = new.to_string();
            }
            rename_rendered(&mut n.symbol, old, new);
            rename_rendered(&mut n.units, old, new);
            rename_translated(&mut n.description, old, new);
        }
        for a in &mut self.acronyms {
            for t in [&mut a.short, &mut a.long, &mut a.description] {
                rename_translated(t, old, new);
            }
        }
    }

    /// Adds `entry`, or replaces the one named `old` with it, in place; a
    /// changed name is changed where the others refer to it.
    pub fn put(&mut self, old: Option<&str>, entry: Entry) -> Result<(), String> {
        self.edited(|set| {
            let name = entry.name().to_string();
            if let Some(old) = old {
                if set.item(old).is_none() {
                    return Err(format!("no entry named {old}"));
                }
                if old != name {
                    set.rename_references(old, &name);
                }
            }
            fn place<T>(list: &mut Vec<T>, at: Option<usize>, item: T) {
                match at {
                    Some(i) => list[i] = item,
                    None => list.push(item),
                }
            }
            let old = old.unwrap_or("");
            // An entry that changes kind leaves its old list.
            let (was_style, was_notation, was_acronym) = (
                set.styles.iter().position(|s| s.name == old),
                set.notations.iter().position(|n| n.name == old),
                set.acronyms.iter().position(|a| a.name == old),
            );
            match entry {
                Entry::Style(s) => {
                    place(&mut set.styles, was_style, s);
                    set.notations.retain(|n| n.name != old || was_notation.is_none());
                    set.acronyms.retain(|a| a.name != old || was_acronym.is_none());
                }
                Entry::Notation(n) => {
                    place(&mut set.notations, was_notation, n);
                    set.styles.retain(|s| s.name != old || was_style.is_none());
                    set.acronyms.retain(|a| a.name != old || was_acronym.is_none());
                }
                Entry::Acronym(a) => {
                    place(&mut set.acronyms, was_acronym, a);
                    set.styles.retain(|s| s.name != old || was_style.is_none());
                    set.notations.retain(|n| n.name != old || was_notation.is_none());
                }
            }
            Ok(())
        })
    }

    /// Removes the entry or style `name`; refused while others use it.
    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        let users = self.users(name);
        if !users.is_empty() {
            return Err(format!("{name} is used by {}", users.join(", ")));
        }
        self.edited(|set| {
            set.styles.retain(|s| s.name != name);
            set.notations.retain(|n| n.name != name);
            set.acronyms.retain(|a| a.name != name);
            Ok(())
        })
    }

    /// Adds group `group`, or replaces the one of key `old`: its
    /// subsections and its entries follow a changed key.
    pub fn put_group(&mut self, old: Option<&str>, group: Group) -> Result<(), String> {
        self.edited(|set| {
            let key = group.key.trim().to_string();
            let parts_ok = !key.is_empty()
                && key.split('.').all(|p| {
                    !p.is_empty()
                        && p != "title"
                        && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                });
            if !parts_ok {
                return Err(format!(
                    "{key:?} is not a usable group key: letters, digits, - and _, with dots between levels"
                ));
            }
            if old != Some(key.as_str()) && set.groups.iter().any(|g| g.key == key) {
                return Err(format!("a group {key} exists"));
            }
            let group = Group { key: key.clone(), title: group.title };
            match old {
                Some(old) => {
                    let i = set.groups.iter().position(|g| g.key == old).ok_or(format!("no group {old}"))?;
                    set.groups[i] = group;
                    let prefix = format!("{old}.");
                    let moved = |k: &str| -> Option<String> {
                        if k == old {
                            Some(key.clone())
                        } else {
                            k.strip_prefix(&prefix).map(|rest| format!("{key}.{rest}"))
                        }
                    };
                    for g in &mut set.groups {
                        if let Some(k) = moved(&g.key) {
                            g.key = k;
                        }
                    }
                    for n in &mut set.notations {
                        if let Some(k) = moved(&n.group) {
                            n.group = k;
                        }
                    }
                    for a in &mut set.acronyms {
                        if let Some(k) = moved(&a.group) {
                            a.group = k;
                        }
                    }
                }
                None => set.groups.push(group),
            }
            // Parents before their children.
            set.groups.sort_by_key(|g| g.key.matches('.').count());
            Ok(())
        })
    }

    /// Removes group `key` and its subsections; their entries go to its
    /// parent (to no group for a top-level one).
    pub fn remove_group(&mut self, key: &str) -> Result<(), String> {
        self.edited(|set| {
            let prefix = format!("{key}.");
            let inside = |k: &str| k == key || k.starts_with(&prefix);
            let parent = key.rsplit_once('.').map(|(p, _)| p.to_string()).unwrap_or_default();
            set.groups.retain(|g| !inside(&g.key));
            for n in set.notations.iter_mut().filter(|n| inside(&n.group)) {
                n.group.clone_from(&parent);
            }
            for a in set.acronyms.iter_mut().filter(|a| inside(&a.group)) {
                a.group.clone_from(&parent);
            }
            Ok(())
        })
    }

    /// The languages, the default first. A removed language loses its
    /// translations; a language cannot be removed while it holds the only
    /// text of a field.
    pub fn set_languages(&mut self, languages: Vec<String>) -> Result<(), String> {
        self.edited(|set| {
            let languages: Vec<String> =
                languages.into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            if languages.is_empty() {
                return Err("at least one language is needed".into());
            }
            if languages.iter().any(|l| !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
                return Err("a language is a code such as en, fr or pt-BR".into());
            }
            let keep = |t: &mut Translated| t.0.retain(|(l, _)| languages.contains(l));
            for s in &mut set.styles {
                keep(&mut s.description);
            }
            for g in &mut set.groups {
                keep(&mut g.title);
            }
            for n in &mut set.notations {
                keep(&mut n.description);
            }
            for a in &mut set.acronyms {
                keep(&mut a.short);
                keep(&mut a.long);
                keep(&mut a.description);
            }
            set.languages = languages;
            Ok(())
        })
    }

    /// A name no entry has, from `base` (letters only): `base`, `baseb`…
    pub fn free_name(&self, base: &str) -> String {
        if self.item(base).is_none() {
            return base.to_string();
        }
        ('b'..='z')
            .map(|c| format!("{base}{c}"))
            .find(|n| self.item(n).is_none())
            .unwrap_or_else(|| format!("{base}zz"))
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn set() -> NotationSet {
        NotationSet::from_toml(
            "languages = ['en', 'fr']\n[styles.vect]\ntemplate = 'bold(#1)'\n[groups.sym]\ntitle = 'Symbols'\n[groups.sym.greek]\ntitle = 'Greek'\n[notations.delta]\ngroup = 'sym.greek'\nsymbol = 'delta'\n[notations.re]\nstyle = 'vect'\nsymbol = 'R_(@{delta})'\ndescription = { en = 'Based on @{delta}', fr = 'Basé sur @{delta}' }\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
        )
        .unwrap()
    }

    #[test]
    fn entries_are_added_renamed_and_removed() {
        let mut s = set();
        let mut delta = s.notations[0].clone();
        delta.name = "thickness".into();
        s.put(Some("delta"), Entry::Notation(delta)).unwrap();
        assert_eq!(s.notations[1].symbol.typst, "R_(@{thickness})", "references follow a rename");
        assert_eq!(s.notations[1].description.0[1].1.typst, "Basé sur @{thickness}");
        let mut style = s.styles[0].clone();
        style.name = "vector".into();
        s.put(Some("vect"), Entry::Style(style)).unwrap();
        assert_eq!(s.notations[1].style, "vector");
        assert!(s.remove("thickness").unwrap_err().contains("used by re"));
        assert!(
            s.put(
                None,
                Entry::Notation(Notation { name: "cfd".into(), symbol: Rendered::both("c"), ..Default::default() })
            )
            .is_err(),
            "a taken name"
        );
        let bad = Notation { name: "speed".into(), symbol: Rendered::both("@{nothing}"), ..Default::default() };
        assert!(s.put(None, Entry::Notation(bad)).unwrap_err().contains("nothing"));
        assert_eq!(s.notations.len(), 2, "an invalid edit changes nothing");
        s.remove("re").unwrap();
        s.remove("thickness").unwrap();
        assert!(s.notations.is_empty());
        assert_eq!(s.free_name("cfd"), "cfdb");
    }

    #[test]
    fn groups_and_languages() {
        let mut s = set();
        s.put_group(
            Some("sym"),
            Group { key: "symbols".into(), title: Translated(vec![("en".into(), Rendered::both("Symbols"))]) },
        )
        .unwrap();
        assert_eq!(s.groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(), ["symbols", "symbols.greek"]);
        assert_eq!(s.notations[0].group, "symbols.greek", "entries follow their group");
        assert!(s.put_group(None, Group { key: "a b".into(), ..Default::default() }).is_err());
        s.remove_group("symbols.greek").unwrap();
        assert_eq!(s.notations[0].group, "symbols", "entries go to the parent");
        s.set_languages(vec!["en".into()]).unwrap();
        assert_eq!(s.notations[1].description.0.len(), 1, "the removed language's texts go");
        assert!(s.set_languages(vec![]).is_err());
        assert!(NotationSet::from_toml(&s.to_toml()).is_ok());
    }
}

// ----- LaTeX -----

/// The LaTeX packages the lists go to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LatexTarget {
    /// `nomencl` for the notations, `acro` for the acronyms.
    #[default]
    NomenclAcro,
    /// `glossaries-extra` for everything, one glossary per group.
    Glossaries,
}

/// An entry of a list.
#[derive(Clone, Copy)]
enum Listed<'a> {
    Notation(&'a Notation),
    Acronym(&'a Acronym),
}

impl Listed<'_> {
    fn sort_key(&self) -> (String, String) {
        let (sort, name) = match self {
            Listed::Notation(n) => (&n.sort, &n.name),
            Listed::Acronym(a) => (&a.sort, &a.name),
        };
        (if sort.is_empty() { name } else { sort }.to_lowercase(), name.clone())
    }
}

/// A section of a list: a group (none for the entries without one), its
/// entries sorted, its subsections.
struct Section<'a> {
    group: Option<&'a Group>,
    entries: Vec<Listed<'a>>,
    subsections: Vec<Section<'a>>,
}

/// A section of a list of notations or acronyms (see [`NotationSet::list`]).
pub struct ListSection<'a> {
    /// 0 for a group, 1 for its subgroups…
    pub depth: usize,
    /// The group's title; `None` for the entries without a group.
    pub title: Option<&'a Translated>,
    pub notations: Vec<&'a Notation>,
    pub acronyms: Vec<&'a Acronym>,
}

const LATEX_HEADINGS: &str = r"\providecommand{\notationtoplevel}{section}
\providecommand{\notationsublevel}{subsection}
\providecommand{\notationheading}[2]{\csname #1\endcsname*{#2}}";

impl NotationSet {
    /// The entries (notations, acronyms, or both) as a tree of sections:
    /// those without a group first, then each group with its subsections;
    /// sections without entries are left out.
    fn sections(&self, notations: bool, acronyms: bool) -> Vec<Section<'_>> {
        fn build<'a>(
            set: &'a NotationSet,
            group: Option<&'a Group>,
            notations: bool,
            acronyms: bool,
        ) -> Option<Section<'a>> {
            let key = group.map(|g| g.key.as_str()).unwrap_or("");
            let mut entries: Vec<Listed<'a>> = vec![];
            if notations {
                entries.extend(set.notations.iter().filter(|n| n.group == key).map(Listed::Notation));
            }
            if acronyms {
                entries.extend(set.acronyms.iter().filter(|a| a.group == key).map(Listed::Acronym));
            }
            entries.sort_by_key(|e| e.sort_key());
            let mut subsections = vec![];
            if let Some(g) = group {
                let prefix = format!("{}.", g.key);
                for child in set.groups.iter().filter(|c| c.key.strip_prefix(&prefix).is_some_and(|r| !r.contains('.')))
                {
                    subsections.extend(build(set, Some(child), notations, acronyms));
                }
            }
            (!entries.is_empty() || !subsections.is_empty()).then_some(Section { group, entries, subsections })
        }
        let mut out = vec![];
        out.extend(build(self, None, notations, acronyms));
        for root in self.groups.iter().filter(|g| !g.key.contains('.')) {
            out.extend(build(self, Some(root), notations, acronyms));
        }
        out
    }

    /// The list of the notations (`notations`) or of the acronyms, as its
    /// sections in reading order, for a writer that lays it out itself:
    /// the entries without a group first, then each group (depth 0) and
    /// its subgroups (depth 1 and further), each sorted.
    pub fn list(&self, notations: bool) -> Vec<ListSection<'_>> {
        fn flatten<'a>(section: Section<'a>, depth: usize, out: &mut Vec<ListSection<'a>>) {
            let (mut listed, mut acronyms) = (vec![], vec![]);
            for entry in section.entries {
                match entry {
                    Listed::Notation(n) => listed.push(n),
                    Listed::Acronym(a) => acronyms.push(a),
                }
            }
            out.push(ListSection { depth, title: section.group.map(|g| &g.title), notations: listed, acronyms });
            for sub in section.subsections {
                flatten(sub, depth + 1, out);
            }
        }
        let mut out = vec![];
        for section in self.sections(notations, !notations) {
            flatten(section, 0, &mut out);
        }
        out
    }

    /// `text` (LaTeX) with its references `@{name}` written for LaTeX: the
    /// command (`{\delta}`, `\norm` for one with arguments) or the acronym
    /// (`\ac{cfd}`, `\gls{cfd}`).
    fn expand_latex(&self, text: &str, acronym_command: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find("@{") {
            let after = &rest[i + 2..];
            let end =
                after.find('}').filter(|&j| j > 0 && after[..j].chars().all(|c| c.is_ascii_alphabetic() || c == '.'));
            let Some(j) = end else {
                out.push_str(&rest[..i + 2]);
                rest = after;
                continue;
            };
            out.push_str(&rest[..i]);
            let name = &after[..j];
            rest = &after[j + 1..];
            match self.item(name) {
                Some(Item::Acronym(_)) => {
                    let _ = write!(out, "\\{acronym_command}{{{}}}", flat_name(name));
                }
                // Arguments follow a command that takes some; braces keep the spaces after the others.
                Some(item) if item.takes_arguments() => {
                    let _ = write!(out, "\\{}", flat_name(name));
                }
                _ => {
                    let _ = write!(out, "{{\\{}}}", flat_name(name));
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// The LaTeX file of the set, in `language` (the default one when empty
    /// or unknown): each style a command of one argument, each notation a
    /// command usable in text and math
    /// (`\newcommand{\velocity}{\ensuremath{\vect{u}}}`), and the lists for
    /// `target`. With nomencl and acro: `\notationnomenclature` declares the
    /// nomenclature entries (before `\printnomenclature`), acronyms are
    /// `\ac{cfd}` and `\notationacronyms` prints their lists. With
    /// glossaries-extra: acronyms are `\gls{cfd}` and `\notationglossaries`
    /// prints every list. `definition` is the defining command
    /// (`newcommand`, `renewcommand`, `providecommand`…).
    pub fn to_latex(&self, language: &str, target: LatexTarget, definition: &str) -> Result<String, String> {
        let default = self.default_language();
        let language = if self.languages.iter().any(|l| l == language) { language } else { default };
        let ac = if target == LatexTarget::NomenclAcro { "ac" } else { "gls" };
        let text =
            |t: &Translated| t.resolve(language, default).map(|r| self.expand_latex(&r.latex, ac)).unwrap_or_default();
        let title = |s: &Section| s.group.map(|g| text(&g.title)).unwrap_or_default();
        let call = |n: &Notation| format!("\\{}{}", flat_name(&n.name), "{\\cdot}".repeat(n.arguments as usize));
        let definition = if definition.is_empty() { "newcommand" } else { definition };

        let mut lines: Vec<String> = vec![format!(
            "% Notations in {language}, for {}, generated by decker from {NOTATIONS_FILE}: edit that file, not this one.",
            if target == LatexTarget::NomenclAcro { "nomencl and acro" } else { "glossaries-extra" }
        )];
        if target == LatexTarget::NomenclAcro {
            lines.extend(
                [
                    r"% In the preamble, after \usepackage{nomencl}, \makenomenclature and",
                    r"% \usepackage{acro}: \input{<this file>}. In the document: \velocity,",
                    r"% \ac{cfd}, and where the lists go: \notationnomenclature\printnomenclature",
                    r"% and \notationacronyms.",
                ]
                .map(String::from),
            );
        } else {
            lines.extend(
                [
                    r"% In the preamble, after \usepackage[nomain]{glossaries-extra}:",
                    r"% \input{<this file>}. In the document: \velocity, \gls{cfd}, and where the",
                    r"% lists go: \notationglossaries.",
                ]
                .map(String::from),
            );
        }
        lines.push(String::new());
        lines.push("% Styles and notations".into());
        for item in self.ordered() {
            match item {
                Item::Style(s) => lines.push(format!(
                    "\\{definition}{{\\{}}}[1]{{\\ensuremath{{{}}}}}",
                    flat_name(&s.name),
                    self.expand_latex(&s.template.latex, ac)
                )),
                Item::Notation(n) => {
                    let body = self.expand_latex(&n.symbol.latex, ac);
                    let body = if n.style.is_empty() { body } else { format!("\\{}{{{body}}}", flat_name(&n.style)) };
                    let arguments = if n.arguments > 0 { format!("[{}]", n.arguments) } else { String::new() };
                    lines.push(format!(
                        "\\{definition}{{\\{}}}{arguments}{{\\ensuremath{{{body}}}}}",
                        flat_name(&n.name)
                    ));
                }
                Item::Acronym(_) => {}
            }
        }
        lines.push(String::new());
        lines.push(LATEX_HEADINGS.into());
        lines.push(String::new());

        // (section, depth, first of its parent) for every section with entries.
        fn leaves<'a, 'b>(sections: &'b [Section<'a>]) -> Vec<(&'b Section<'a>, u8, bool)> {
            let mut out = vec![];
            for s in sections {
                if !s.entries.is_empty() {
                    out.push((s, 1, true));
                }
                for (i, sub) in s.subsections.iter().enumerate() {
                    out.push((sub, 2, i == 0 && s.entries.is_empty()));
                }
            }
            out
        }
        let parent_title = |sections: &[Section], s: &Section| -> String {
            let parent = s.group.and_then(|g| g.key.rsplit_once('.')).map(|(p, _)| p).unwrap_or("");
            sections.iter().find(|x| x.group.is_some_and(|g| g.key == parent)).map(&title).unwrap_or_default()
        };
        let group_tag = |s: &Section| format!("notation-{}", s.group.map(|g| g.key.as_str()).unwrap_or("none"));

        if target == LatexTarget::NomenclAcro {
            // nomencl tells groups apart by the first letter of the sort
            // prefix: A is for the notations without a group.
            let sections = self.sections(true, false);
            let all = leaves(&sections);
            let grouped = all.iter().filter(|(s, _, _)| s.group.is_some()).count();
            if grouped > 25 {
                return Err(format!(
                    "{grouped} groups have notations: nomencl tells at most 25 apart (use glossaries)"
                ));
            }
            lines.push("% Nomenclature (nomencl)".into());
            lines.push(r"\providecommand{\nomunit}[1]{\renewcommand{\nomentryend}{\hspace*{\fill}#1}}".into());
            let mut letters = 'B'..='Z';
            let (mut entries, mut headings) = (vec![], vec![]);
            for (section, depth, first) in &all {
                let letter = match (grouped > 0, section.group) {
                    (false, _) => String::new(),
                    (true, None) => "A".to_string(),
                    (true, Some(_)) => letters.next().map(String::from).unwrap_or_default(),
                };
                if section.group.is_some() {
                    let mut items = String::new();
                    if *depth == 2 && *first {
                        let _ = write!(items, "\\item[\\large\\bfseries {}]", parent_title(&sections, section));
                    }
                    let weight = if *depth == 1 { r"\large\bfseries" } else { r"\bfseries" };
                    let _ = write!(items, "\\item[{weight} {}]", title(section));
                    headings.push(format!("\\@namedef{{notation@group@{letter}}}{{{items}}}"));
                }
                for e in &section.entries {
                    let Listed::Notation(n) = e else { continue };
                    let mut description = text(&n.description);
                    if !n.units.latex.is_empty() {
                        let _ = write!(description, "\\nomunit{{{}}}", self.expand_latex(&n.units.latex, ac));
                    }
                    entries.push(format!(
                        "  \\nomenclature[{letter}{}]{{${}$}}{{{description}}}%",
                        e.sort_key().0,
                        call(n)
                    ));
                }
            }
            if !headings.is_empty() {
                lines.push(r"\makeatletter".into());
                lines.extend(headings);
                lines.push(r"\renewcommand{\nomgroup}[1]{\@ifundefined{notation@group@#1}{}{%".into());
                lines.push(r"  \@nameuse{notation@group@#1}}}".into());
                lines.push(r"\makeatother".into());
            }
            lines.push(r"\newcommand{\notationnomenclature}{%".into());
            lines.extend(entries);
            lines.push("}".into());
            lines.push(String::new());

            lines.push("% Acronyms and abbreviations (acro)".into());
            for a in &self.acronyms {
                // acro adds the period at the end of a sentence itself.
                let short = text(&a.short);
                let short = match short.strip_suffix('.') {
                    Some(s) => format!("{s}\\acdot"),
                    None => short,
                };
                let mut properties = vec![
                    format!("short = {{{short}}}"),
                    format!("long = {{{}}}", text(&a.long)),
                    format!("tag = {{notation-{}}}", if a.group.is_empty() { "none" } else { &a.group }),
                ];
                if !a.sort.is_empty() {
                    properties.push(format!("sort = {{{}}}", a.sort));
                }
                if a.abbreviation {
                    properties.push("first-style = short".into());
                }
                let description = text(&a.description);
                if !description.is_empty() {
                    properties.push(format!("extra = {{{description}}}"));
                }
                lines.push(format!("\\DeclareAcronym{{{}}}{{{}}}", flat_name(&a.name), properties.join(", ")));
            }
            lines.push(r"\newcommand{\notationacronyms}{%".into());
            let sections = self.sections(false, true);
            for (section, depth, first) in leaves(&sections) {
                if section.group.is_some() {
                    if depth == 2 && first {
                        lines.push(format!(
                            "  \\notationheading{{\\notationtoplevel}}{{{}}}%",
                            parent_title(&sections, section)
                        ));
                    }
                    let level = if depth == 1 { r"\notationtoplevel" } else { r"\notationsublevel" };
                    lines.push(format!("  \\notationheading{{{level}}}{{{}}}%", title(section)));
                }
                lines.push(format!("  \\printacronyms[include={}, heading=none, display=all]%", group_tag(section)));
            }
            lines.push("}".into());
        } else {
            let sections = self.sections(true, true);
            let all = leaves(&sections);
            lines.extend(
                [
                    "% Glossaries (glossaries-extra), one per group, sorted in their order of definition",
                    r"\makenoidxglossaries",
                    r"\setabbreviationstyle[acronym]{long-short}",
                    r"\setabbreviationstyle[abbreviation]{short-nolong}",
                    r"\glssetcategoryattribute{abbreviation}{discardperiod}{true}",
                ]
                .map(String::from),
            );
            for (section, _, _) in &all {
                lines.push(format!("\\newglossary*{{{}}}{{{}}}", group_tag(section), title(section)));
            }
            for (section, _, _) in &all {
                let glossary = group_tag(section);
                for e in &section.entries {
                    let sort = e.sort_key().0;
                    match e {
                        Listed::Notation(n) => {
                            let mut fields = vec![
                                format!("type={glossary}"),
                                format!("name={{${}$}}", call(n)),
                                format!("description={{{}}}", text(&n.description)),
                                format!("sort={{{sort}}}"),
                            ];
                            if !n.units.latex.is_empty() {
                                fields.push(format!("symbol={{{}}}", self.expand_latex(&n.units.latex, ac)));
                            }
                            lines.push(format!(
                                "\\newglossaryentry{{{}}}{{{}}}",
                                flat_name(&n.name),
                                fields.join(", ")
                            ));
                        }
                        Listed::Acronym(a) => {
                            let command = if a.abbreviation { "newabbreviation" } else { "newacronym" };
                            let mut options = vec![format!("type={glossary}"), format!("sort={{{sort}}}")];
                            if a.abbreviation {
                                options.push("category=abbreviation".into());
                            }
                            let description = text(&a.description);
                            if !description.is_empty() {
                                options.push(format!("description={{{description}}}"));
                            }
                            lines.push(format!(
                                "\\{command}[{}]{{{}}}{{{}}}{{{}}}",
                                options.join(", "),
                                flat_name(&a.name),
                                text(&a.short),
                                text(&a.long)
                            ));
                        }
                    }
                }
            }
            lines.push(r"\newcommand{\notationglossaries}{%".into());
            lines.push(r"  \glsaddallunused".into());
            for (section, depth, first) in &all {
                if section.group.is_some() {
                    if *depth == 2 && *first {
                        lines.push(format!(
                            "  \\notationheading{{\\notationtoplevel}}{{{}}}%",
                            parent_title(&sections, section)
                        ));
                    }
                    let level = if *depth == 1 { r"\notationtoplevel" } else { r"\notationsublevel" };
                    lines.push(format!("  \\notationheading{{{level}}}{{{}}}%", title(section)));
                }
                let style =
                    if section.entries.iter().any(|e| matches!(e, Listed::Notation(_))) { "long4col" } else { "long" };
                lines.push(format!(
                    "  {{\\renewcommand*{{\\glossarysection}}[2][]{{}}\\printnoidxglossary[type={}, sort=def, style={style}, nonumberlist]}}%",
                    group_tag(section)
                ));
            }
            lines.push("}".into());
        }
        Ok(lines.join("\n") + "\n")
    }
}

#[cfg(test)]
mod latex_tests {
    use super::*;

    #[test]
    fn nomencl_and_acro() {
        let s = NotationSet::from_toml(
            r#"languages = ["en", "fr"]
[styles.vect]
template = { latex = '\boldsymbol{#1}', typst = 'bold(#1)' }
[groups.symbols]
title = { en = "Symbols", fr = "Symboles" }
[groups.symbols.greek]
title = { en = "Greek letters", fr = "Lettres grecques" }
[groups.acronyms]
title = "Acronyms"
[notations.velocity]
group = "symbols"
style = "vect"
symbol = 'u'
description = { en = "Velocity", fr = "Vitesse" }
units = { latex = '\si{\metre\per\second}', typst = 'm/s' }
[notations.redelta]
sort = "re delta"
symbol = { latex = '\mathit{Re}_{@{blthickness}}', typst = 'italic("Re")_(@{blthickness})' }
description = "Reynolds number based on @{blthickness}, in @{cfd}"
[notations.blthickness]
group = "symbols.greek"
symbol = { latex = '\delta', typst = 'delta' }
description = "Boundary-layer thickness"
[notations.norm]
arguments = 1
symbol = { latex = '\left\lVert #1 \right\rVert', typst = 'lr(|| #1 ||)' }
[acronyms.cfd]
group = "acronyms"
short = { en = "CFD", fr = "MFN" }
long = { en = "computational fluid dynamics", fr = "mécanique des fluides numérique" }
[abbreviations.wrt]
short = "w.r.t."
long = "with respect to"
"#,
        )
        .unwrap();
        let tex = s.to_latex("fr", LatexTarget::NomenclAcro, "").unwrap();
        assert!(tex.contains(r"\newcommand{\vect}[1]{\ensuremath{\boldsymbol{#1}}}"), "{tex}");
        assert!(tex.contains(r"\newcommand{\velocity}{\ensuremath{\vect{u}}}"));
        assert!(tex.contains(r"\newcommand{\norm}[1]{\ensuremath{\left\lVert #1 \right\rVert}}"));
        let (delta, re) =
            (tex.find(r"\newcommand{\blthickness}").unwrap(), tex.find(r"\newcommand{\redelta}").unwrap());
        assert!(delta < re, "a command after the one it uses");
        assert!(tex.contains(r"\newcommand{\redelta}{\ensuremath{\mathit{Re}_{{\blthickness}}}}"));
        // The nomenclature: A without group, then a letter per group, titles as nomencl groups.
        assert!(tex.contains(r"  \nomenclature[Anorm]{$\norm{\cdot}$}{}%"));
        assert!(tex.contains(
            r"  \nomenclature[Are delta]{$\redelta$}{Reynolds number based on {\blthickness}, in \ac{cfd}}%"
        ));
        assert!(tex.contains(r"  \nomenclature[Bvelocity]{$\velocity$}{Vitesse\nomunit{\si{\metre\per\second}}}%"));
        assert!(tex.contains(r"\@namedef{notation@group@B}{\item[\large\bfseries Symboles]}"));
        assert!(tex.contains(r"\@namedef{notation@group@C}{\item[\bfseries Lettres grecques]}"));
        assert!(tex.contains(
            r"\DeclareAcronym{cfd}{short = {MFN}, long = {mécanique des fluides numérique}, tag = {notation-acronyms}}"
        ));
        assert!(tex.contains(r"\DeclareAcronym{wrt}{short = {w.r.t\acdot}, long = {with respect to}, tag = {notation-none}, first-style = short}"));
        assert!(tex.contains("  \\printacronyms[include=notation-none, heading=none, display=all]%\n  \\notationheading{\\notationtoplevel}{Acronyms}%\n  \\printacronyms[include=notation-acronyms, heading=none, display=all]%"));

        let gls = s.to_latex("", LatexTarget::Glossaries, "providecommand").unwrap();
        assert!(gls.contains(r"\providecommand{\velocity}{\ensuremath{\vect{u}}}"));
        assert!(gls.contains(r"\newglossary*{notation-symbols.greek}{Greek letters}"));
        assert!(gls.contains(r"\newglossaryentry{velocity}{type=notation-symbols, name={$\velocity$}, description={Velocity}, sort={velocity}, symbol={\si{\metre\per\second}}}"));
        assert!(gls.contains(r"in \gls{cfd}}"));
        assert!(
            gls.contains(r"\newacronym[type=notation-acronyms, sort={cfd}]{cfd}{CFD}{computational fluid dynamics}")
        );
        assert!(gls.contains(
            r"\newabbreviation[type=notation-none, sort={wrt}, category=abbreviation]{wrt}{w.r.t.}{with respect to}"
        ));
        assert!(gls.contains("style=long4col") && gls.contains("style=long,"));
    }
}
