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
            Some(j) if j > 0 && after[..j].chars().all(|c| c.is_ascii_alphabetic()) => {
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
    name.len() >= 2 && name.chars().all(|c| c.is_ascii_alphabetic())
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
        let mut seen = HashSet::new();
        for item in self.items() {
            let name = item.name();
            if !valid_name(name) {
                out.push(format!("{name:?}: a name is two letters or more, without digits or signs"));
            }
            if !seen.insert(name.to_string()) {
                out.push(format!("{name:?}: the name is used twice"));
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
            let end = after.find('}').filter(|&j| j > 0 && after[..j].chars().all(|c| c.is_ascii_alphabetic()));
            let Some(j) = end else {
                out.push_str(&rest[..i + 2]);
                rest = after;
                continue;
            };
            out.push_str(&rest[..i]);
            let name = &after[..j];
            rest = &after[j + 1..];
            if math && self.item(name).is_some_and(|it| it.takes_arguments()) {
                out.push_str(name);
            } else {
                out.push('#');
                out.push_str(name);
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
            format!("{}({text})", n.style)
        }
    }

    /// The Typst module of the set, in `language` (the default one when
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
                Item::Style(s) => function(&s.name, 1, &self.expand(&s.template.typst, true)),
                Item::Notation(n) if n.arguments > 0 => function(&n.name, n.arguments, &self.symbol(n)),
                Item::Notation(n) => format!("#let {} = ${}$", n.name, self.symbol(n)),
                Item::Acronym(a) => format!(
                    "#let {} = notation-acronym({}, {}, {}, expand: {})",
                    a.name,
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
                let mut call = n.name.clone();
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
        let mut set = NotationSet { languages, styles: vec![], groups: vec![], notations: vec![], acronyms: vec![] };
        for (name, v) in table(&top, "styles", &mut problems) {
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
        for (name, v) in table(&top, "notations", &mut problems) {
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
            for (name, v) in table(&top, key, &mut problems) {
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

    /// The notation file's text.
    pub fn to_toml(&self) -> String {
        use toml::{Table, Value};
        let rendered = |r: &Rendered| -> Value {
            if r.latex == r.typst {
                Value::String(r.typst.clone())
            } else {
                let mut t = Table::new();
                t.insert("latex".into(), Value::String(r.latex.clone()));
                t.insert("typst".into(), Value::String(r.typst.clone()));
                Value::Table(t)
            }
        };
        let default = self.default_language();
        let translated = |t: &Translated| -> Option<Value> {
            let filled: Vec<&(String, Rendered)> = t.0.iter().filter(|(_, r)| !r.is_empty()).collect();
            match filled.as_slice() {
                [] => None,
                [(lang, r)] if lang == default => Some(rendered(r)),
                _ => {
                    let mut table = Table::new();
                    for (lang, r) in filled {
                        table.insert(lang.clone(), rendered(r));
                    }
                    Some(Value::Table(table))
                }
            }
        };
        let put = |t: &mut Table, key: &str, v: &str| {
            if !v.is_empty() {
                t.insert(key.into(), Value::String(v.to_string()));
            }
        };
        let put_tags = |t: &mut Table, tags: &[String]| {
            if !tags.is_empty() {
                t.insert("tags".into(), Value::Array(tags.iter().cloned().map(Value::String).collect()));
            }
        };
        let mut top = Table::new();
        top.insert("version".into(), Value::Integer(FILE_VERSION));
        top.insert("languages".into(), Value::Array(self.languages.iter().cloned().map(Value::String).collect()));
        let mut styles = Table::new();
        for s in &self.styles {
            let mut t = Table::new();
            t.insert("template".into(), rendered(&s.template));
            if let Some(d) = translated(&s.description) {
                t.insert("description".into(), d);
            }
            styles.insert(s.name.clone(), Value::Table(t));
        }
        let mut groups = Table::new();
        for g in &self.groups {
            let mut at = &mut groups;
            for part in g.key.split('.') {
                at = at
                    .entry(part.to_string())
                    .or_insert_with(|| Value::Table(Table::new()))
                    .as_table_mut()
                    .expect("groups are tables");
            }
            if let Some(title) = translated(&g.title) {
                at.insert("title".into(), title);
            }
        }
        let mut notations = Table::new();
        for n in &self.notations {
            let mut t = Table::new();
            put(&mut t, "group", &n.group);
            put(&mut t, "style", &n.style);
            if n.arguments > 0 {
                t.insert("arguments".into(), Value::Integer(n.arguments.into()));
            }
            put(&mut t, "sort", &n.sort);
            put_tags(&mut t, &n.tags);
            t.insert("symbol".into(), rendered(&n.symbol));
            if let Some(d) = translated(&n.description) {
                t.insert("description".into(), d);
            }
            if !n.units.is_empty() {
                t.insert("units".into(), rendered(&n.units));
            }
            notations.insert(n.name.clone(), Value::Table(t));
        }
        let (mut acronyms, mut abbreviations) = (Table::new(), Table::new());
        for a in &self.acronyms {
            let mut t = Table::new();
            put(&mut t, "group", &a.group);
            put(&mut t, "sort", &a.sort);
            put_tags(&mut t, &a.tags);
            for (key, v) in [("short", &a.short), ("long", &a.long), ("description", &a.description)] {
                if let Some(x) = translated(v) {
                    t.insert(key.into(), x);
                }
            }
            let into = if a.abbreviation { &mut abbreviations } else { &mut acronyms };
            into.insert(a.name.clone(), Value::Table(t));
        }
        for (key, t) in [
            ("styles", styles),
            ("groups", groups),
            ("notations", notations),
            ("acronyms", acronyms),
            ("abbreviations", abbreviations),
        ] {
            if !t.is_empty() {
                top.insert(key.into(), Value::Table(t));
            }
        }
        toml::to_string(&top).unwrap_or_default()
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
        assert_eq!(NotationSet::from_toml(&set.to_toml()).unwrap(), set, "{}", set.to_toml());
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
