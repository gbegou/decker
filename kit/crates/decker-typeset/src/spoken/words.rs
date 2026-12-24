//! The words formulas are said with, one table for each language.
//!
//! To add a language: copy a table, translate it, name it in [`of`], and add a line to the test of
//! every language in `tests.rs`. Somebody who reads mathematics aloud in that language should hear it.

/// Words around one or two things: `{a}` and `{b}` stand for them.
pub(super) struct Pattern {
    /// Around things of one word each: "a over b".
    short: &'static str,
    /// Around longer ones, whose end must be told: "fraction a plus b, over c, end fraction".
    long: &'static str,
}

impl Pattern {
    /// The words, around these things.
    pub(super) fn fill(&self, a: &str, b: &str) -> String {
        let pattern = if a.contains(' ') || b.contains(' ') { self.long } else { self.short };
        let mut said = String::new();
        // Piece by piece, not with two `replace`: what stands for `{a}` may hold a `{b}`.
        for (rank, piece) in pattern.split('{').enumerate() {
            match (rank, piece.strip_prefix("a}"), piece.strip_prefix("b}")) {
                (0, ..) => said.push_str(piece),
                (_, Some(after), _) => said.extend([a, after]),
                (_, _, Some(after)) => said.extend([b, after]),
                // A brace of its own.
                _ => said.extend(["{", piece]),
            }
        }
        said
    }
}

/// The words of a language.
pub(super) struct Words {
    /// The small Greek letters, from alpha to omega, without the final sigma.
    greek: Option<[&'static str; 24]>,
    /// A capital Greek letter.
    capital: Pattern,
    /// The signs that have a name here; another is left to the screen reader.
    signs: &'static [(char, &'static str)],
    /// What is said after a letter for an accent.
    accents: &'static [(char, &'static str)],
    /// The names of functions that are not said as they are written.
    operators: &'static [(&'static str, &'static str)],
    /// `a` over `b`.
    pub(super) fraction: Pattern,
    /// An exponent.
    pub(super) power: Pattern,
    /// An index under the line.
    pub(super) index: Pattern,
    /// A square root.
    pub(super) root: Pattern,
    /// A cube root.
    pub(super) cube_root: Pattern,
    /// The root of `a` whose index is `b`.
    pub(super) nth_root: Pattern,
    /// The limits of a sum or an integral, from `a` to `b`.
    pub(super) range: Pattern,
    /// What stands under a sum or a limit when nothing is over it.
    pub(super) domain: Pattern,
    /// What stands under a limit: where it is taken.
    pub(super) toward: Pattern,
    /// `a` choose `b`.
    pub(super) binomial: Pattern,
    /// The rows of a matrix.
    pub(super) matrix: Pattern,
    /// The parts of a column.
    pub(super) vector: Pattern,
    /// The cases of a definition.
    pub(super) cases: Pattern,
    /// What is between two bars.
    pub(super) absolute: Pattern,
    /// What is between two double bars.
    pub(super) norm: Pattern,
    /// The exponent 2.
    pub(super) squared: &'static str,
    /// The exponent 3.
    pub(super) cubed: &'static str,
    /// The mark of a derivative.
    pub(super) prime: &'static str,
    /// Between a sum and what it is of.
    pub(super) of: &'static str,
    /// What an empty formula says.
    pub(super) empty: &'static str,
}

/// The words of a language by its code; the signs themselves for a language without words here.
pub(super) fn of(language: &str) -> &'static Words {
    match language {
        "en" => &ENGLISH,
        "fr" => &FRENCH,
        "de" => &GERMAN,
        "es" => &SPANISH,
        _ => &SIGNS,
    }
}

impl Words {
    /// The name of a sign, or the sign itself.
    pub(super) fn sign(&self, sign: char) -> String {
        if let Some(name) = self.greek_letter(sign) {
            return name;
        }
        // The forms of a sign that are said the same.
        let sign = match sign {
            '-' => '−',
            '*' => '∗',
            '·' => '⋅',
            '∕' => '/',
            '⟶' => '→',
            '⋯' | '⋮' => '…',
            '⊆' => '⊂',
            _ => sign,
        };
        find(self.signs, sign).map_or_else(|| sign.to_string(), str::to_string)
    }

    /// The name of a Greek letter; `None` for another sign, or when letters have no name here.
    fn greek_letter(&self, letter: char) -> Option<String> {
        /// The small letters, in the order of the names.
        const SMALL: &str = "αβγδεζηθικλμνξοπρστυφχψω";
        let plain = match letter {
            'ϵ' => 'ε',
            'ϑ' => 'θ',
            'ϕ' => 'φ',
            'ϱ' => 'ρ',
            'ς' => 'σ',
            'ϖ' => 'π',
            'ϰ' => 'κ',
            _ => letter,
        };
        let small = plain.to_lowercase().next()?;
        let name = self.greek.as_ref()?[SMALL.chars().position(|one| one == small)?];
        Some(if small == plain { name.to_string() } else { self.capital.fill(name, "") })
    }

    /// What is said after a letter for its accent, given as a combining character; the accent as
    /// it is when it has no name.
    pub(super) fn accent(&self, accent: char) -> String {
        // An arrow of either length, a line of either kind.
        let accent = match accent {
            '\u{20d1}' | '→' => '\u{20d7}',
            '\u{305}' => '\u{304}',
            _ => accent,
        };
        find(self.accents, accent).map_or_else(|| accent.to_string(), str::to_string)
    }

    /// The name of a function: `lim`, `sin`.
    pub(super) fn operator(&self, name: &str) -> String {
        find(self.operators, name.trim()).unwrap_or_else(|| name.trim()).to_string()
    }
}

/// What stands for a key in a short table.
fn find<K: PartialEq>(table: &[(K, &'static str)], key: K) -> Option<&'static str> {
    table.iter().find(|(one, _)| *one == key).map(|(_, words)| *words)
}

/// English.
static ENGLISH: Words = Words {
    greek: Some([
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu",
        "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi", "psi", "omega",
    ]),
    capital: Pattern { short: "capital {a}", long: "capital {a}" },
    signs: &[
        ('=', "equals"),
        ('≠', "is not equal to"),
        ('≈', "is about"),
        ('∼', "is similar to"),
        ('∝', "is proportional to"),
        ('≡', "is identical to"),
        ('<', "is less than"),
        ('>', "is greater than"),
        ('≤', "is at most"),
        ('≥', "is at least"),
        ('≪', "is much less than"),
        ('≫', "is much greater than"),
        ('+', "plus"),
        ('−', "minus"),
        ('±', "plus or minus"),
        ('×', "times"),
        ('⋅', "times"),
        ('∗', "star"),
        ('/', "over"),
        ('→', "to"),
        ('↦', "maps to"),
        ('⇒', "implies"),
        ('⇔', "if and only if"),
        ('∈', "in"),
        ('∉', "not in"),
        ('⊂', "is a subset of"),
        ('∪', "union"),
        ('∩', "intersection"),
        ('∅', "the empty set"),
        ('∀', "for all"),
        ('∃', "there exists"),
        ('∞', "infinity"),
        ('∂', "partial"),
        ('∇', "nabla"),
        ('∫', "integral"),
        ('∮', "closed integral"),
        ('∑', "sum"),
        ('∏', "product"),
        ('(', "open parenthesis"),
        (')', "close parenthesis"),
        ('…', "and so on"),
        ('†', "dagger"),
        ('∘', "composed with"),
        ('⊗', "tensor"),
        ('|', "bar"),
        (':', "colon"),
    ],
    accents: &[
        ('\u{302}', "hat"),
        ('\u{303}', "tilde"),
        ('\u{304}', "bar"),
        ('\u{332}', "underlined"),
        ('\u{307}', "dot"),
        ('\u{308}', "double dot"),
        ('\u{20d7}', "vector"),
    ],
    operators: &[("lim", "limit")],
    fraction: Pattern { short: "{a} over {b}", long: "fraction {a}, over {b}, end fraction" },
    power: Pattern { short: "to the power {a}", long: "to the power {a}, end power" },
    index: Pattern { short: "sub {a}", long: "sub {a}, end sub" },
    root: Pattern { short: "square root of {a}", long: "square root of {a}, end root" },
    cube_root: Pattern { short: "cube root of {a}", long: "cube root of {a}, end root" },
    nth_root: Pattern { short: "root {b} of {a}", long: "root {b} of {a}, end root" },
    range: Pattern { short: "from {a} to {b}", long: "from {a} to {b}" },
    domain: Pattern { short: "over {a}", long: "over {a}" },
    toward: Pattern { short: "as {a}", long: "as {a}" },
    binomial: Pattern { short: "{a} choose {b}", long: "{a} choose {b}" },
    matrix: Pattern { short: "matrix of rows: {a}, end matrix", long: "matrix of rows: {a}, end matrix" },
    vector: Pattern { short: "vector of {a}, end vector", long: "vector of {a}, end vector" },
    cases: Pattern { short: "cases: {a}, end cases", long: "cases: {a}, end cases" },
    absolute: Pattern { short: "absolute value of {a}", long: "absolute value of {a}, end absolute value" },
    norm: Pattern { short: "norm of {a}", long: "norm of {a}, end norm" },
    squared: "squared",
    cubed: "cubed",
    prime: "prime",
    of: "of",
    empty: "empty formula",
};

/// French.
static FRENCH: Words = Words {
    greek: Some([
        "alpha", "bêta", "gamma", "delta", "epsilon", "zêta", "êta", "thêta", "iota", "kappa", "lambda", "mu", "nu",
        "xi", "omicron", "pi", "rhô", "sigma", "tau", "upsilon", "phi", "khi", "psi", "oméga",
    ]),
    capital: Pattern { short: "{a} majuscule", long: "{a} majuscule" },
    signs: &[
        ('=', "égale"),
        ('≠', "différent de"),
        ('≈', "environ égal à"),
        ('∼', "équivalent à"),
        ('∝', "proportionnel à"),
        ('≡', "identique à"),
        ('<', "inférieur à"),
        ('>', "supérieur à"),
        ('≤', "inférieur ou égal à"),
        ('≥', "supérieur ou égal à"),
        ('≪', "très inférieur à"),
        ('≫', "très supérieur à"),
        ('+', "plus"),
        ('−', "moins"),
        ('±', "plus ou moins"),
        ('×', "fois"),
        ('⋅', "fois"),
        ('∗', "étoile"),
        ('/', "sur"),
        ('→', "vers"),
        ('↦', "donne"),
        ('⇒', "implique"),
        ('⇔', "équivaut à"),
        ('∈', "appartient à"),
        ('∉', "n’appartient pas à"),
        ('⊂', "inclus dans"),
        ('∪', "union"),
        ('∩', "inter"),
        ('∅', "ensemble vide"),
        ('∀', "pour tout"),
        ('∃', "il existe"),
        ('∞', "infini"),
        ('∂', "d rond"),
        ('∇', "nabla"),
        ('∫', "intégrale"),
        ('∮', "intégrale fermée"),
        ('∑', "somme"),
        ('∏', "produit"),
        ('(', "parenthèse ouvrante"),
        (')', "parenthèse fermante"),
        ('…', "et ainsi de suite"),
        ('†', "dague"),
        ('∘', "rond"),
        ('⊗', "tensoriel"),
        ('|', "barre"),
        (':', "deux points"),
    ],
    accents: &[
        ('\u{302}', "chapeau"),
        ('\u{303}', "tilde"),
        ('\u{304}', "barre"),
        ('\u{332}', "souligné"),
        ('\u{307}', "point"),
        ('\u{308}', "deux points"),
        ('\u{20d7}', "vecteur"),
    ],
    operators: &[("lim", "limite")],
    fraction: Pattern { short: "{a} sur {b}", long: "fraction {a}, sur {b}, fin de fraction" },
    power: Pattern { short: "puissance {a}", long: "puissance {a}, fin de puissance" },
    index: Pattern { short: "indice {a}", long: "indice {a}, fin d’indice" },
    root: Pattern { short: "racine carrée de {a}", long: "racine carrée de {a}, fin de racine" },
    cube_root: Pattern { short: "racine cubique de {a}", long: "racine cubique de {a}, fin de racine" },
    nth_root: Pattern { short: "racine d’indice {b} de {a}", long: "racine d’indice {b} de {a}, fin de racine" },
    range: Pattern { short: "de {a} à {b}", long: "de {a} à {b}" },
    domain: Pattern { short: "sur {a}", long: "sur {a}" },
    toward: Pattern { short: "quand {a}", long: "quand {a}" },
    binomial: Pattern { short: "{b} parmi {a}", long: "{b} parmi {a}" },
    matrix: Pattern {
        short: "matrice de lignes : {a}, fin de matrice",
        long: "matrice de lignes : {a}, fin de matrice",
    },
    vector: Pattern { short: "vecteur de {a}, fin de vecteur", long: "vecteur de {a}, fin de vecteur" },
    cases: Pattern { short: "cas : {a}, fin des cas", long: "cas : {a}, fin des cas" },
    absolute: Pattern { short: "valeur absolue de {a}", long: "valeur absolue de {a}, fin de valeur absolue" },
    norm: Pattern { short: "norme de {a}", long: "norme de {a}, fin de norme" },
    squared: "au carré",
    cubed: "au cube",
    prime: "prime",
    of: "de",
    empty: "formule vide",
};

/// German.
static GERMAN: Words = Words {
    greek: Some([
        "Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta", "Iota", "Kappa", "Lambda", "My", "Ny",
        "Xi", "Omikron", "Pi", "Rho", "Sigma", "Tau", "Ypsilon", "Phi", "Chi", "Psi", "Omega",
    ]),
    capital: Pattern { short: "großes {a}", long: "großes {a}" },
    signs: &[
        ('=', "gleich"),
        ('≠', "ungleich"),
        ('≈', "ungefähr gleich"),
        ('∼', "ähnlich zu"),
        ('∝', "proportional zu"),
        ('≡', "identisch zu"),
        ('<', "kleiner als"),
        ('>', "größer als"),
        ('≤', "kleiner oder gleich"),
        ('≥', "größer oder gleich"),
        ('≪', "viel kleiner als"),
        ('≫', "viel größer als"),
        ('+', "plus"),
        ('−', "minus"),
        ('±', "plus minus"),
        ('×', "mal"),
        ('⋅', "mal"),
        ('∗', "Stern"),
        ('/', "durch"),
        ('→', "gegen"),
        ('↦', "wird abgebildet auf"),
        ('⇒', "daraus folgt"),
        ('⇔', "genau dann wenn"),
        ('∈', "Element von"),
        ('∉', "nicht Element von"),
        ('⊂', "Teilmenge von"),
        ('∪', "vereinigt mit"),
        ('∩', "geschnitten mit"),
        ('∅', "leere Menge"),
        ('∀', "für alle"),
        ('∃', "es existiert"),
        ('∞', "unendlich"),
        ('∂', "partiell"),
        ('∇', "Nabla"),
        ('∫', "Integral"),
        ('∮', "geschlossenes Integral"),
        ('∑', "Summe"),
        ('∏', "Produkt"),
        ('(', "Klammer auf"),
        (')', "Klammer zu"),
        ('…', "und so weiter"),
        ('†', "Dagger"),
        ('∘', "verknüpft mit"),
        ('⊗', "Tensor"),
        ('|', "Strich"),
        (':', "Doppelpunkt"),
    ],
    accents: &[
        ('\u{302}', "Dach"),
        ('\u{303}', "Tilde"),
        ('\u{304}', "quer"),
        ('\u{332}', "unterstrichen"),
        ('\u{307}', "Punkt"),
        ('\u{308}', "zwei Punkte"),
        ('\u{20d7}', "Vektor"),
    ],
    operators: &[("lim", "Grenzwert")],
    fraction: Pattern { short: "{a} durch {b}", long: "Bruch {a}, durch {b}, Ende Bruch" },
    power: Pattern { short: "hoch {a}", long: "hoch {a}, Ende Exponent" },
    index: Pattern { short: "Index {a}", long: "Index {a}, Ende Index" },
    root: Pattern { short: "Wurzel aus {a}", long: "Wurzel aus {a}, Ende Wurzel" },
    cube_root: Pattern { short: "dritte Wurzel aus {a}", long: "dritte Wurzel aus {a}, Ende Wurzel" },
    nth_root: Pattern {
        short: "Wurzel mit Exponent {b} aus {a}",
        long: "Wurzel mit Exponent {b} aus {a}, Ende Wurzel",
    },
    range: Pattern { short: "von {a} bis {b}", long: "von {a} bis {b}" },
    domain: Pattern { short: "über {a}", long: "über {a}" },
    toward: Pattern { short: "für {a}", long: "für {a}" },
    binomial: Pattern { short: "{a} über {b}", long: "{a} über {b}" },
    matrix: Pattern { short: "Matrix mit Zeilen: {a}, Ende Matrix", long: "Matrix mit Zeilen: {a}, Ende Matrix" },
    vector: Pattern { short: "Vektor aus {a}, Ende Vektor", long: "Vektor aus {a}, Ende Vektor" },
    cases: Pattern { short: "Fälle: {a}, Ende Fälle", long: "Fälle: {a}, Ende Fälle" },
    absolute: Pattern { short: "Betrag von {a}", long: "Betrag von {a}, Ende Betrag" },
    norm: Pattern { short: "Norm von {a}", long: "Norm von {a}, Ende Norm" },
    squared: "hoch 2",
    cubed: "hoch 3",
    prime: "Strich",
    of: "von",
    empty: "leere Formel",
};

/// Spanish.
static SPANISH: Words = Words {
    greek: Some([
        "alfa", "beta", "gamma", "delta", "épsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu",
        "xi", "ómicron", "pi", "ro", "sigma", "tau", "ípsilon", "fi", "ji", "psi", "omega",
    ]),
    capital: Pattern { short: "{a} mayúscula", long: "{a} mayúscula" },
    signs: &[
        ('=', "igual a"),
        ('≠', "distinto de"),
        ('≈', "aproximadamente igual a"),
        ('∼', "semejante a"),
        ('∝', "proporcional a"),
        ('≡', "idéntico a"),
        ('<', "menor que"),
        ('>', "mayor que"),
        ('≤', "menor o igual que"),
        ('≥', "mayor o igual que"),
        ('≪', "mucho menor que"),
        ('≫', "mucho mayor que"),
        ('+', "más"),
        ('−', "menos"),
        ('±', "más menos"),
        ('×', "por"),
        ('⋅', "por"),
        ('∗', "asterisco"),
        ('/', "entre"),
        ('→', "tiende a"),
        ('↦', "se asigna a"),
        ('⇒', "implica"),
        ('⇔', "si y solo si"),
        ('∈', "pertenece a"),
        ('∉', "no pertenece a"),
        ('⊂', "contenido en"),
        ('∪', "unión"),
        ('∩', "intersección"),
        ('∅', "conjunto vacío"),
        ('∀', "para todo"),
        ('∃', "existe"),
        ('∞', "infinito"),
        ('∂', "derivada parcial"),
        ('∇', "nabla"),
        ('∫', "integral"),
        ('∮', "integral cerrada"),
        ('∑', "suma"),
        ('∏', "producto"),
        ('(', "abre paréntesis"),
        (')', "cierra paréntesis"),
        ('…', "etcétera"),
        ('†', "daga"),
        ('∘', "compuesto con"),
        ('⊗', "tensorial"),
        ('|', "barra"),
        (':', "dos puntos"),
    ],
    accents: &[
        ('\u{302}', "circunflejo"),
        ('\u{303}', "virgulilla"),
        ('\u{304}', "barra"),
        ('\u{332}', "subrayado"),
        ('\u{307}', "punto"),
        ('\u{308}', "dos puntos"),
        ('\u{20d7}', "vector"),
    ],
    operators: &[("lim", "límite")],
    fraction: Pattern { short: "{a} entre {b}", long: "fracción {a}, entre {b}, fin de fracción" },
    power: Pattern { short: "elevado a {a}", long: "elevado a {a}, fin de exponente" },
    index: Pattern { short: "subíndice {a}", long: "subíndice {a}, fin de subíndice" },
    root: Pattern { short: "raíz cuadrada de {a}", long: "raíz cuadrada de {a}, fin de raíz" },
    cube_root: Pattern { short: "raíz cúbica de {a}", long: "raíz cúbica de {a}, fin de raíz" },
    nth_root: Pattern { short: "raíz de índice {b} de {a}", long: "raíz de índice {b} de {a}, fin de raíz" },
    range: Pattern { short: "desde {a} hasta {b}", long: "desde {a} hasta {b}" },
    domain: Pattern { short: "sobre {a}", long: "sobre {a}" },
    toward: Pattern { short: "cuando {a}", long: "cuando {a}" },
    binomial: Pattern { short: "{a} sobre {b}", long: "{a} sobre {b}" },
    matrix: Pattern { short: "matriz de filas: {a}, fin de matriz", long: "matriz de filas: {a}, fin de matriz" },
    vector: Pattern { short: "vector de {a}, fin de vector", long: "vector de {a}, fin de vector" },
    cases: Pattern { short: "casos: {a}, fin de casos", long: "casos: {a}, fin de casos" },
    absolute: Pattern { short: "valor absoluto de {a}", long: "valor absoluto de {a}, fin de valor absoluto" },
    norm: Pattern { short: "norma de {a}", long: "norma de {a}, fin de norma" },
    squared: "al cuadrado",
    cubed: "al cubo",
    prime: "prima",
    of: "de",
    empty: "fórmula vacía",
};

/// No language: the formula on one line, with its signs.
static SIGNS: Words = Words {
    greek: None,
    capital: Pattern { short: "{a}", long: "{a}" },
    signs: &[],
    accents: &[],
    operators: &[],
    fraction: Pattern { short: "{a}/{b}", long: "({a})/({b})" },
    power: Pattern { short: "^{a}", long: "^({a})" },
    index: Pattern { short: "_{a}", long: "_({a})" },
    root: Pattern { short: "√{a}", long: "√({a})" },
    cube_root: Pattern { short: "∛{a}", long: "∛({a})" },
    nth_root: Pattern { short: "√[{b}]{a}", long: "√[{b}]({a})" },
    range: Pattern { short: "_{a}^{b}", long: "_({a})^({b})" },
    domain: Pattern { short: "_{a}", long: "_({a})" },
    toward: Pattern { short: "_{a}", long: "_({a})" },
    binomial: Pattern { short: "({a} ¦ {b})", long: "({a} ¦ {b})" },
    matrix: Pattern { short: "({a})", long: "({a})" },
    vector: Pattern { short: "({a})", long: "({a})" },
    cases: Pattern { short: "{{a}", long: "{{a}" },
    absolute: Pattern { short: "|{a}|", long: "|{a}|" },
    norm: Pattern { short: "‖{a}‖", long: "‖{a}‖" },
    squared: "²",
    cubed: "³",
    prime: "′",
    of: "",
    empty: "∅",
};
