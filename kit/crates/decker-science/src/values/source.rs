//! The text of a file of values, changed one value at a time: the comments, the order and the other values stay
//! as somebody wrote them.

use toml::Table;

use super::compute::renamed_in_compute;
use super::{Amount, Value, Values};

/// The text with a value put in, in the place of the one that has its name, or at the end. `None` for `value`
/// takes it out. A field decker does not know stays with its value.
///
/// ```
/// use decker_science::values::{with_value, Amount, Value};
///
/// let text = "# The pump\n[values.D1]\nvalue = 0.2 # old\nsource = \"p. 3\"\n\n# Water\n[values.rho]\nvalue = 998\n";
/// let value = Value {
///     name: "D1".into(), value: Amount::Number(0.25), unit: "m".into(), digits: Some(3), description: String::new(),
///     compute: String::new(),
/// };
/// let changed = with_value(text, "D1", Some(&value));
/// assert_eq!(
///     changed,
///     "# The pump\n[values.D1]\nvalue = 0.25\nunit = \"m\"\ndigits = 3\nsource = \"p. 3\"\n\n# Water\n[values.rho]\nvalue = 998\n",
/// );
/// assert_eq!(with_value(&changed, "D1", None), "# Water\n[values.rho]\nvalue = 998\n");
/// ```
#[must_use]
pub fn with_value(text: &str, name: &str, value: Option<&Value>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let written = value.map(|value| {
        let mut written = section(value);
        let old = place_of(&lines, name).map_or(&[][..], |(at, end)| &lines[at + 1..end]);
        let is_unknown = |line: &&&str| {
            let key = line.split_once('=').map(|(key, _)| key.trim().trim_matches('"'));
            key.is_some_and(|key| !key.starts_with('#') && !FIELDS.contains(&key))
        };
        written.extend(old.iter().filter(is_unknown).flat_map(|line| [*line, "\n"]));
        written
    });
    with_section(&lines, name, written.as_deref())
}

/// The fields of a value.
const FIELDS: [&str; 5] = ["value", "unit", "digits", "description", "compute"];

/// The text where a value has another name, in its own place and in what is computed from it.
///
/// ```
/// use decker_science::values::renamed;
///
/// let text = "[values]\nU = 2\n[values.D]\nvalue = 1 # m\n[values.Q]\ncompute = \"D * U\"\n";
/// assert_eq!(renamed(text, "D", "d1"), "[values]\nU = 2\n[values.d1]\nvalue = 1 # m\n[values.Q]\ncompute = \"d1 * U\"\n");
/// assert_eq!(renamed(text, "U", "V"), "[values]\nV = 2\n[values.D]\nvalue = 1 # m\n[values.Q]\ncompute = \"D * V\"\n");
/// ```
#[must_use]
pub fn renamed(text: &str, from: &str, to: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let at = place_of(&lines, from).map(|(at, _)| at).or_else(|| short_line(&lines, from));
    let mut lines: Vec<String> = lines.into_iter().map(String::from).collect();
    if let Some(line) = at.and_then(|at| lines.get_mut(at)) {
        // After the point of `[values.D]`; a line in short starts with the name.
        let name = if line.trim_start().starts_with('[') { line.find('.').map_or(0, |point| point + 1) } else { 0 };
        *line = format!("{}{}", &line[..name], line[name..].replacen(from, to, 1));
    }
    let mut out: String = lines.iter().flat_map(|line| [line.as_str(), "\n"]).collect();
    let computed = Values::given(&out).map(|(values, _)| values.list).unwrap_or_default();
    for value in computed.iter().filter(|value| value.is_computed()) {
        let compute = renamed_in_compute(&value.compute, from, to);
        if compute != value.compute {
            out = with_value(&out, &value.name, Some(&Value { compute, ..value.clone() }));
        }
    }
    out
}

/// The lines with a section in the place of the one of a value, or at the end; `None` takes it out.
fn with_section(lines: &[&str], name: &str, section: Option<&str>) -> String {
    if let Some((at, end)) = place_of(lines, name) {
        return match section {
            Some(section) => joined(&lines[..at], section, &lines[end..]),
            None => {
                let is_comment = |line: &&str| line.trim_start().starts_with('#');
                let start = lines[..at].iter().rposition(|line| !is_comment(line)).map_or(0, |at| at + 1);
                let blank = lines[end..].iter().take_while(|line| line.trim().is_empty()).count();
                joined(&lines[..start], "", &lines[end + blank..])
            }
        };
    }
    // `D1 = 0.25` under `[values]`, in short.
    let rest = match short_line(lines, name) {
        Some(at) => joined(&lines[..at], "", &lines[at + 1..]),
        None => joined(lines, "", &[]),
    };
    section.map_or_else(|| rest.clone(), |section| appended(&rest, section))
}

/// Where the table of a value is: its first line, and the line after its last.
fn place_of(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let at = lines.iter().position(|line| header_of(line) == Some(name))?;
    let next = lines[at + 1..].iter().position(|line| line.trim_start().starts_with('['));
    let mut end = next.map_or(lines.len(), |next| at + 1 + next);
    // The comments above the next table, and the blank lines, are not of this one.
    while end > at + 1 && is_idle(lines[end - 1]) {
        end -= 1;
    }
    Some((at, end))
}

/// Our text with what they changed since `base`: a value they added, changed or took out. `None` when we both
/// changed the same one, or when a text cannot be read: somebody has to choose then.
///
/// ```
/// use decker_science::values::merge;
///
/// let base = "[values.a]\nvalue = 1\n";
/// let ours = "[values.a]\nvalue = 1\n\n[values.b]\nvalue = 2\n";
/// let theirs = "[values.a]\nvalue = 3 # measured\n\n[values.c]\nvalue = 4\n";
/// let merged = "[values.a]\nvalue = 3 # measured\n\n[values.b]\nvalue = 2\n\n[values.c]\nvalue = 4\n";
/// assert_eq!(merge(base, ours, theirs).as_deref(), Some(merged));
/// assert_eq!(merge(base, "[values.a]\nvalue = 2\n", theirs), None);
/// ```
pub fn merge(base: &str, ours: &str, theirs: &str) -> Option<String> {
    let (base, mine, their) = (tables(base)?, tables(ours)?, tables(theirs)?);
    if their.1 != base.1 && their.1 != mine.1 {
        return None;
    }
    let their_lines: Vec<&str> = theirs.lines().collect();
    let mut merged = ours.to_string();
    let gone = base.0.keys().filter(|name| !their.0.contains_key(*name));
    for name in their.0.keys().chain(gone) {
        let (was, own, now) = (base.0.get(name), mine.0.get(name), their.0.get(name));
        if now == was || now == own {
            continue;
        }
        if own != was {
            return None;
        }
        let section = now.map(|now| match place_of(&their_lines, name) {
            Some((at, end)) => joined(&their_lines[at..end], "", &[]),
            // Written in short.
            None => format!("[values.{name}]\nvalue = {now}\n"),
        });
        merged = with_section(&merged.lines().collect::<Vec<_>>(), name, section.as_deref());
    }
    Some(merged)
}

/// The values of a text by name, as TOML, and what else it has.
fn tables(text: &str) -> Option<(Table, Table)> {
    let mut others: Table = toml::from_str(text).ok()?;
    match others.remove("values") {
        Some(toml::Value::Table(values)) => Some((values, others)),
        Some(_) => None,
        None => Some((Table::new(), others)),
    }
}

/// The name of the value whose table starts on a line, `[values.D1]`.
fn header_of(line: &str) -> Option<&str> {
    let inner = line.trim().strip_prefix('[')?.split(']').next()?;
    let (table, name) = inner.split_once('.')?;
    (table.trim() == "values").then(|| name.trim().trim_matches('"'))
}

/// The line of a value written in short, under `[values]`.
fn short_line(lines: &[&str], name: &str) -> Option<usize> {
    let table = lines.iter().position(|line| line.split('#').next().is_some_and(|line| line.trim() == "[values]"))?;
    let after = lines[table + 1..].iter().take_while(|line| !line.trim_start().starts_with('['));
    let is_it = |line: &&str| line.split_once('=').is_some_and(|(key, _)| key.trim() == name);
    after.into_iter().position(is_it).map(|at| table + 1 + at)
}

/// Whether a line has nothing but a comment.
fn is_idle(line: &str) -> bool {
    line.trim().is_empty() || line.trim_start().starts_with('#')
}

/// The lines before, a section, and the lines after.
fn joined(before: &[&str], section: &str, after: &[&str]) -> String {
    let mut out: String = before.iter().flat_map(|line| [*line, "\n"]).collect();
    out.push_str(section);
    out.extend(after.iter().flat_map(|line| [*line, "\n"]));
    out
}

/// A text with a section after it, and a blank line between the two.
fn appended(text: &str, section: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() {
        section.to_string()
    } else {
        format!("{text}\n\n{section}")
    }
}

/// The table of a value.
fn section(value: &Value) -> String {
    let words = |words: &str| toml::Value::String(words.to_string()).to_string();
    let amount = match &value.value {
        // Digits with no exponent and no decimals are an integer for a reader.
        Amount::Number(number) if number.fract() == 0.0 && number.abs() < 1e15 => format!("{number:.0}"),
        Amount::Number(number) => toml::Value::Float(*number).to_string(),
        Amount::Word(word) => words(word),
    };
    let given =
        if value.is_computed() { format!("compute = {}", words(&value.compute)) } else { format!("value = {amount}") };
    let mut out = format!("[values.{}]\n{given}\n", value.name);
    if !value.unit.is_empty() {
        out.push_str(&format!("unit = {}\n", words(&value.unit)));
    }
    if let Some(digits) = value.digits {
        out.push_str(&format!("digits = {digits}\n"));
    }
    if !value.description.is_empty() {
        out.push_str(&format!("description = {}\n", words(&value.description)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::Values;
    use super::*;

    /// A value that is a number alone.
    fn number(name: &str, value: f64) -> Value {
        Value {
            name: name.into(),
            value: Amount::Number(value),
            unit: String::new(),
            digits: None,
            description: String::new(),
            compute: String::new(),
        }
    }

    #[test]
    fn a_new_value_goes_at_the_end_and_a_short_one_gets_its_table() {
        assert_eq!(with_value("", "a", Some(&number("a", 2.0))), "[values.a]\nvalue = 2\n");
        let text = "[values]\na = 1 # one\nb = 2\n";
        let changed = with_value(text, "a", Some(&number("a", 1.5)));
        assert_eq!(changed, "[values]\nb = 2\n\n[values.a]\nvalue = 1.5\n");
        assert_eq!(with_value(text, "b", None), "[values]\na = 1 # one\n");
        assert_eq!(with_value(text, "c", None), text);
    }

    #[test]
    fn what_is_written_is_read_back() {
        let value = Value {
            name: "steel".into(),
            value: Amount::Word("S\"355\"".into()),
            unit: "N/mm^2".into(),
            digits: Some(2),
            description: "the \\ grade".into(),
            compute: String::new(),
        };
        let (values, wrong) = Values::parse(&with_value("", "steel", Some(&value))).expect("TOML");
        assert_eq!((values.list, wrong), (vec![value], vec![]));
        let (values, _) = Values::parse(&with_value("", "x", Some(&number("x", -1.25e-9)))).expect("TOML");
        assert_eq!(values.list[0].value, Amount::Number(-1.25e-9));
        let double = Value { compute: "2 * 3".into(), ..number("x", 6.0) };
        let (values, _) = Values::parse(&with_value("[values.x]\nvalue = 1\n", "x", Some(&double))).expect("TOML");
        assert_eq!(values.list, [double]);
    }
}
