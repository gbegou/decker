//! How many arguments each command and environment takes, as data.
//!
//! LaTeX source does not say where the arguments of a command end: `\section{Intro}` takes
//! the group after it, `\alpha{x}` does not (the braces are a group of their own). The
//! reader looks the command up in a table of [`Signature`]s. A signature is written as a
//! short string, in the letters of LaTeX's own `xparse` package:
//!
//! - `s`, first if present: the command may be followed by a star (`\section*`);
//! - `o`: an optional argument in brackets (`[…]`);
//! - `m`: a mandatory argument, a group or else a single character or command (as in
//!   `\frac12`);
//! - `g`: a group in braces that may be left out, right after what comes before it.
//!
//! ```
//! use decker_tex::{ArgumentKind, Signature, Signatures};
//!
//! let mut signatures = Signatures::builtin();
//! assert_eq!(signatures.command("section"), Some(&Signature::parse("som")?));
//! signatures.add_command("affil", "om")?;
//! let affil = signatures.command("affil").unwrap();
//! assert_eq!(affil.arguments, [ArgumentKind::Optional, ArgumentKind::Mandatory]);
//! # Ok::<(), decker_tex::TexError>(())
//! ```
//!
//! A command that is not in the table takes no argument. Environments have their own
//! table (the arguments after `\begin{name}`), and a third one lists the environments
//! whose body is a formula (`equation`, `align`, …).

use std::collections::BTreeMap;

use crate::TexError;

/// The kind of one argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArgumentKind {
    /// In brackets, and may be left out.
    Optional,
    /// A group, or else one character or one command.
    Mandatory,
    /// A group that may be left out: `\abstract` takes one or five, by the class.
    Braced,
}

/// The arguments a command or an environment takes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signature {
    /// Whether a star may follow the name.
    pub star: bool,
    /// The arguments, in order.
    pub arguments: Vec<ArgumentKind>,
}

impl Signature {
    /// Reads a signature from its letters: `s` (first), `o`, `m` and `g`.
    ///
    /// # Errors
    ///
    /// [`TexError::Signature`] when the text holds another letter, or `s` elsewhere than
    /// first.
    pub fn parse(letters: &str) -> Result<Signature, TexError> {
        let mut signature = Signature::default();
        for (index, letter) in letters.chars().enumerate() {
            match letter {
                's' if index == 0 => signature.star = true,
                'o' => signature.arguments.push(ArgumentKind::Optional),
                'm' => signature.arguments.push(ArgumentKind::Mandatory),
                'g' => signature.arguments.push(ArgumentKind::Braced),
                _ => return Err(TexError::Signature { letters: letters.to_string(), letter }),
            }
        }
        Ok(signature)
    }
}

/// The tables of signatures: of commands, of environments, and the list of the
/// environments whose body is a formula.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signatures {
    /// Commands, by name without the backslash.
    commands: BTreeMap<String, Signature>,
    /// Environments, by name (with its star, if any: `figure*` is a name of its own).
    environments: BTreeMap<String, Signature>,
    /// Formula environments, with whether they are displayed (`false` only for `math`).
    math_environments: BTreeMap<String, bool>,
}

impl Signatures {
    /// Empty tables: every command and every environment takes no argument.
    pub fn empty() -> Signatures {
        Signatures::default()
    }

    /// The tables for the common commands of articles.
    pub fn builtin() -> Signatures {
        let mut signatures = Signatures::default();
        // Each entry of the tables below is checked by a test, so none is dropped here.
        for (name, letters) in COMMANDS {
            if let Ok(signature) = Signature::parse(letters) {
                signatures.commands.insert((*name).to_string(), signature);
            }
        }
        for (name, letters) in ENVIRONMENTS {
            if let Ok(signature) = Signature::parse(letters) {
                signatures.environments.insert((*name).to_string(), signature);
            }
        }
        for (name, letters) in MATH_ENVIRONMENTS {
            // `math` is the only inline one, and it has no starred form.
            let display = *name != "math";
            let names = if display { vec![name.to_string(), format!("{name}*")] } else { vec![name.to_string()] };
            for name in names {
                if let Ok(signature) = Signature::parse(letters) {
                    signatures.environments.insert(name.clone(), signature);
                }
                signatures.math_environments.insert(name, display);
            }
        }
        signatures
    }

    /// Adds or replaces the signature of a command.
    ///
    /// # Errors
    ///
    /// [`TexError::Signature`] when `letters` is not a signature (see [`Signature::parse`]).
    pub fn add_command(&mut self, name: &str, letters: &str) -> Result<(), TexError> {
        self.commands.insert(name.to_string(), Signature::parse(letters)?);
        Ok(())
    }

    /// Adds or replaces the signature of an environment.
    ///
    /// # Errors
    ///
    /// [`TexError::Signature`] when `letters` is not a signature (see [`Signature::parse`]).
    pub fn add_environment(&mut self, name: &str, letters: &str) -> Result<(), TexError> {
        self.environments.insert(name.to_string(), Signature::parse(letters)?);
        Ok(())
    }

    /// Makes an environment a formula, displayed or inline.
    pub fn add_math_environment(&mut self, name: &str, display: bool) {
        self.math_environments.insert(name.to_string(), display);
    }

    /// The signature of a command, if it is in the table.
    pub fn command(&self, name: &str) -> Option<&Signature> {
        self.commands.get(name)
    }

    /// The signature of an environment, if it is in the table.
    pub fn environment(&self, name: &str) -> Option<&Signature> {
        self.environments.get(name)
    }

    /// For a formula environment, whether it is displayed; `None` for other environments.
    pub fn math_environment(&self, name: &str) -> Option<bool> {
        self.math_environments.get(name).copied()
    }
}

/// The built-in commands and their signatures.
pub const COMMANDS: &[(&str, &str)] = &[
    // The document and its packages.
    ("documentclass", "om"),
    ("usepackage", "om"),
    ("RequirePackage", "om"),
    ("input", "m"),
    ("include", "m"),
    // The title.
    ("title", "om"),
    ("author", "om"),
    ("date", "m"),
    ("thanks", "m"),
    ("affiliation", "om"),
    ("address", "om"),
    ("institute", "m"),
    ("email", "om"),
    ("keywords", "m"),
    // Sections.
    ("part", "som"),
    ("chapter", "som"),
    ("section", "som"),
    ("subsection", "som"),
    ("subsubsection", "som"),
    ("paragraph", "som"),
    ("subparagraph", "som"),
    ("appendix", ""),
    // Styles of text.
    ("textbf", "m"),
    ("textit", "m"),
    ("textsl", "m"),
    ("textsc", "m"),
    ("st", "m"),
    ("ding", "m"),
    // Panels of a figure: `\subfloat[list][caption]{…}`, `\subcaptionbox{caption}[width]{…}`.
    ("subfloat", "oom"),
    ("subfigure", "oom"),
    ("subcaptionbox", "omoom"),
    ("texttt", "m"),
    ("textrm", "m"),
    ("textsf", "m"),
    ("textup", "m"),
    ("textmd", "m"),
    ("textnormal", "m"),
    ("emph", "m"),
    ("underline", "m"),
    ("textsuperscript", "m"),
    ("textsubscript", "m"),
    ("mbox", "m"),
    ("fbox", "m"),
    ("textcolor", "omm"),
    ("color", "om"),
    ("colorbox", "omm"),
    // Citations, references, labels and notes.
    ("cite", "soom"),
    ("citep", "soom"),
    ("citet", "soom"),
    ("citealp", "soom"),
    ("citealt", "soom"),
    ("citeauthor", "soom"),
    ("citeyear", "soom"),
    ("citeyearpar", "soom"),
    ("parencite", "soom"),
    ("textcite", "soom"),
    ("autocite", "soom"),
    ("footcite", "soom"),
    ("nocite", "m"),
    ("ref", "sm"),
    ("eqref", "sm"),
    ("pageref", "sm"),
    ("autoref", "sm"),
    ("cref", "sm"),
    ("Cref", "sm"),
    ("nameref", "sm"),
    ("label", "m"),
    ("footnote", "om"),
    ("footnotemark", "o"),
    ("footnotetext", "om"),
    ("titlenote", "m"),
    ("tnoteref", "m"),
    ("tnotetext", "om"),
    ("href", "mm"),
    ("url", "m"),
    ("bibliography", "m"),
    ("bibliographystyle", "m"),
    ("bibitem", "om"),
    // Figures, tables, lists and layout.
    ("includegraphics", "som"),
    ("caption", "om"),
    ("captionof", "smom"),
    ("item", "o"),
    ("multicolumn", "mmm"),
    ("multirow", "mmm"),
    ("cline", "m"),
    ("\\", "so"),
    ("newline", ""),
    ("linebreak", "o"),
    ("vspace", "sm"),
    ("hspace", "sm"),
    ("setcounter", "mm"),
    ("setlength", "mm"),
    ("newtheorem", "smomo"),
    // Mathematics.
    ("frac", "mm"),
    ("dfrac", "mm"),
    ("tfrac", "mm"),
    ("binom", "mm"),
    ("dbinom", "mm"),
    ("tbinom", "mm"),
    ("sqrt", "om"),
    ("mathbf", "m"),
    ("mathrm", "m"),
    ("mathit", "m"),
    ("mathsf", "m"),
    ("mathtt", "m"),
    ("mathcal", "m"),
    ("mathbb", "m"),
    ("mathfrak", "m"),
    ("mathscr", "m"),
    ("boldsymbol", "m"),
    ("bm", "m"),
    ("text", "m"),
    ("operatorname", "sm"),
    ("hat", "m"),
    ("widehat", "m"),
    ("bar", "m"),
    ("overline", "m"),
    ("tilde", "m"),
    ("widetilde", "m"),
    ("vec", "m"),
    ("dot", "m"),
    ("ddot", "m"),
    ("check", "m"),
    ("breve", "m"),
    ("acute", "m"),
    ("grave", "m"),
    ("overbrace", "m"),
    ("underbrace", "m"),
    ("overset", "mm"),
    ("underset", "mm"),
    ("stackrel", "mm"),
    ("xrightarrow", "om"),
    ("xleftarrow", "om"),
    ("substack", "m"),
    ("pmod", "m"),
    ("tag", "sm"),
    ("intertext", "m"),
    ("phantom", "m"),
    ("hphantom", "m"),
    ("vphantom", "m"),
    ("boxed", "m"),
    ("cancel", "m"),
    ("not", "m"),
    ("cfrac", "omm"),
    ("dddot", "m"),
    ("ddddot", "m"),
    ("mathring", "m"),
    ("overrightarrow", "m"),
    ("overleftarrow", "m"),
    ("overleftrightarrow", "m"),
    ("bcancel", "m"),
    ("xcancel", "m"),
    ("mathop", "m"),
    ("mathrel", "m"),
    ("mathbin", "m"),
    ("mathord", "m"),
    ("mathopen", "m"),
    ("mathclose", "m"),
    ("mathpunct", "m"),
    ("mathinner", "m"),
    ("mathds", "m"),
    ("mathbbm", "m"),
    ("Bbb", "m"),
    ("mathbfit", "m"),
    ("pmb", "m"),
    ("hbox", "m"),
    ("ensuremath", "m"),
    ("smash", "om"),
    ("mathllap", "m"),
    ("mathrlap", "m"),
    ("mathclap", "m"),
    ("pod", "m"),
    // Packages of physics and units: physics, braket, nicefrac, siunitx. The forms with
    // a second argument in braces (`\braket{a}{b}`) read it as the group after.
    ("abs", "sm"),
    ("norm", "sm"),
    ("ket", "m"),
    ("bra", "m"),
    ("braket", "m"),
    ("ketbra", "mm"),
    ("expval", "m"),
    ("ev", "m"),
    ("comm", "smm"),
    ("acomm", "smm"),
    ("nicefrac", "omm"),
    ("si", "om"),
    ("unit", "om"),
    ("SI", "omm"),
    // Delimiters: the argument is the delimiter itself, `(` or `\{` or `.`.
    ("left", "m"),
    ("right", "m"),
    ("middle", "m"),
    ("big", "m"),
    ("Big", "m"),
    ("bigg", "m"),
    ("Bigg", "m"),
    ("bigl", "m"),
    ("bigr", "m"),
    ("Bigl", "m"),
    ("Bigr", "m"),
    ("biggl", "m"),
    ("biggr", "m"),
    ("Biggl", "m"),
    ("Biggr", "m"),
    ("bigm", "m"),
    ("Bigm", "m"),
    ("biggm", "m"),
    ("Biggm", "m"),
];

/// The built-in environments that take arguments, and their signatures.
pub const ENVIRONMENTS: &[(&str, &str)] = &[
    ("figure", "o"),
    ("figure*", "o"),
    ("table", "o"),
    ("table*", "o"),
    ("tabular", "om"),
    ("tabular*", "mom"),
    ("tabularx", "mm"),
    ("longtable", "om"),
    ("array", "om"),
    // The alignments inside a formula: `[t]` places them, `{2}` counts their columns.
    ("aligned", "o"),
    ("gathered", "o"),
    ("alignedat", "om"),
    ("multlined", "o"),
    ("subarray", "m"),
    ("minipage", "ooom"),
    ("subfigure", "om"),
    ("wrapfigure", "omom"),
    ("itemize", "o"),
    ("enumerate", "o"),
    ("description", "o"),
    ("thebibliography", "m"),
    ("multicols", "m"),
    ("lstlisting", "o"),
    ("listing", "o"),
    ("Verbatim", "o"),
    ("minted", "om"),
    ("theorem", "o"),
    ("lemma", "o"),
    ("proposition", "o"),
    ("corollary", "o"),
    ("definition", "o"),
    ("remark", "o"),
    ("example", "o"),
    ("proof", "o"),
];

/// The built-in formula environments and their signatures. Each comes with and without a
/// star (`align`, `align*`); all are displayed but `math`.
pub const MATH_ENVIRONMENTS: &[(&str, &str)] = &[
    ("equation", ""),
    ("align", ""),
    ("gather", ""),
    ("multline", ""),
    ("flalign", ""),
    ("alignat", "m"),
    ("eqnarray", ""),
    ("displaymath", ""),
    ("math", ""),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_signature_is_well_formed() {
        for (name, letters) in COMMANDS.iter().chain(ENVIRONMENTS).chain(MATH_ENVIRONMENTS) {
            assert!(Signature::parse(letters).is_ok(), "{name}: {letters}");
        }
    }

    #[test]
    fn a_signature_with_an_unknown_letter_is_refused() {
        assert!(Signature::parse("mx").is_err());
        assert!(Signature::parse("ms").is_err());
    }

    #[test]
    fn the_commands_and_alignments_of_formulas_take_their_arguments() {
        let parsed = crate::read("\\mathrel{=} \\bigm| \\begin{aligned}[t] a \\end{aligned}");
        let relation = parsed.nodes[0].as_command().unwrap();
        assert_eq!(relation.mandatory_text(0).as_deref(), Some("="));
        assert_eq!(parsed.nodes[2].as_command().unwrap().mandatory_text(0).as_deref(), Some("|"));
        let aligned = parsed.nodes[4].as_environment().unwrap();
        assert_eq!(aligned.optional_text(0).as_deref(), Some("t"));
        assert_eq!(aligned.text().trim(), "a");
    }

    #[test]
    fn math_environments_come_with_and_without_a_star() {
        let signatures = Signatures::builtin();
        assert_eq!(signatures.math_environment("align*"), Some(true));
        assert_eq!(signatures.math_environment("math"), Some(false));
        assert_eq!(signatures.math_environment("figure"), None);
        assert!(signatures.environment("alignat*").is_some());
    }
}
