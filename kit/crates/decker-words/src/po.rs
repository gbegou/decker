//! Reads a file of translations, in the format of gettext, as `apps/ui/src/words/po.ts` does.

/// A sentence of the Rust code with its translation.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// The English, its holes named.
    pub english: String,
    /// The translation.
    pub text: String,
}

/// The sentences of the Rust code that are translated: the texts of the windows have a name (`msgctxt`)
/// and are left out.
pub fn read(file: &str) -> Vec<Entry> {
    file.replace("\r\n", "\n").split("\n\n").filter_map(entry).collect()
}

/// One entry; `None` for one with a name, with no translation, or the header.
fn entry(part: &str) -> Option<Entry> {
    let (mut english, mut text) = (String::new(), String::new());
    let mut in_text = false;
    for line in part.lines() {
        if line.starts_with("msgctxt ") {
            return None;
        }
        if line.starts_with('#') {
            continue;
        }
        in_text = line.starts_with("msgstr ") || (in_text && line.starts_with('"'));
        let into = if in_text { &mut text } else { &mut english };
        into.push_str(&unquoted(line));
    }
    (!english.is_empty() && !text.is_empty()).then_some(Entry { english, text })
}

/// The text between the quotes of a line.
fn unquoted(line: &str) -> String {
    let inside = line.split_once('"').and_then(|(_, rest)| rest.rsplit_once('"')).map_or("", |(inside, _)| inside);
    let mut text = String::new();
    let mut letters = inside.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => text.extend(letters.next().map(|sign| match sign {
                'n' => '\n',
                't' => '\t',
                other => other,
            })),
            _ => text.push(letter),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentences_without_a_name_are_read() {
        let file = "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\n#: a\nmsgctxt \"save\"\nmsgid \"Save\"\nmsgstr \"Enregistrer\"\n\n\
                    #: b\nmsgid \"Not \\\"now\\\"\"\nmsgstr \"Pas \"\n\"maintenant\"\n\nmsgid \"Later\"\nmsgstr \"\"\n";
        assert_eq!(read(file), [Entry { english: "Not \"now\"".into(), text: "Pas maintenant".into() }]);
    }
}
