//! Answer spaces in LaTeX: a command for each form, which draws it with rules alone, without a package. LaTeX exports
//! define the commands they use; pandoc is given what they stand for.

use decker_doc::{AnswerForm, AnswerSpace};

/// A form of answer space, as a command of LaTeX that takes its height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Macro {
    /// The name of the command.
    name: &'static str,
    /// What it stands for, `#1` being the height.
    body: &'static str,
}

/// Lines 8 mm apart: as many boxes with a rule at their foot as the height has room for.
const LINES: Macro = Macro {
    name: "answerlines",
    body: r"\par\nopagebreak\noindent\vbox to #1{\leaders\vbox to 8mm{\vfil\hrule width\linewidth height0.2pt}\vfill}\par",
};
/// Squares of 5 mm: rows of boxes with a rule at their left, each with a rule at its foot.
const SQUARES: Macro = Macro {
    name: "answersquares",
    body: r"\par\nopagebreak\noindent\vbox to #1{\offinterlineskip\hrule width\linewidth height0.2pt\kern-0.2pt%
  \leaders\vbox to 5mm{\offinterlineskip\hbox to\linewidth{\leaders\hbox to 5mm{\vrule width0.2pt height4.9mm depth0pt\hfil}\hfill
  \vrule width0.2pt height4.9mm depth0pt}\vfil\hrule width\linewidth height0.2pt}\vfill}\par",
};
/// An empty frame.
const BOX: Macro = Macro {
    name: "answerbox",
    body: r"\par\nopagebreak\noindent\framebox[\linewidth]{\rule{0pt}{\dimexpr#1-2\fboxsep\relax}}\par",
};
/// White paper.
const BLANK: Macro = Macro { name: "answerblank", body: r"\par\nopagebreak\vspace*{#1}\par" };

/// The command that draws a form; `None` for no space.
pub(crate) fn macro_of(form: AnswerForm) -> Option<Macro> {
    match form {
        AnswerForm::Lines => Some(LINES),
        AnswerForm::Squares => Some(SQUARES),
        AnswerForm::Box => Some(BOX),
        AnswerForm::Blank => Some(BLANK),
        AnswerForm::None => None,
    }
}

impl Macro {
    /// Its definition, for the preamble.
    pub(crate) fn defined(self) -> String {
        format!("\\newcommand{{\\{}}}[1]{{%\n  {}}}\n", self.name, self.body)
    }
}

/// The heights of a space, in centimeters: one, or several when it has more lines than a page. Each is kept whole.
fn heights(answer: &AnswerSpace) -> Vec<f64> {
    /// How many lines go on one page.
    const MOST: usize = 20;
    if answer.form != AnswerForm::Lines {
        return vec![answer.height()];
    }
    let (whole, rest) = (answer.rows() / MOST, answer.rows() % MOST);
    let rows = std::iter::repeat_n(MOST, whole).chain((rest > 0).then_some(rest));
    #[allow(clippy::cast_precision_loss)]
    rows.map(|rows| rows as f64 * AnswerSpace::LINE).collect()
}

/// A height as LaTeX reads it. A hair more, for the last line to fit whatever TeX rounds.
fn length(height: f64) -> String {
    format!("{:.2}cm", height + 0.01)
}

/// The points of a question, at the right.
fn points_line(points: Option<&str>) -> Option<String> {
    points.map(|points| format!("\\nopagebreak\\hspace*{{\\fill}}{}", points.replace('\u{a0}', "~")))
}

/// An answer space with the commands of the preamble, and the points of its question, at the right.
pub(crate) fn written(answer: &AnswerSpace, points: Option<&str>) -> String {
    let command = macro_of(answer.form);
    let spaces = command
        .iter()
        .flat_map(|drawn| heights(answer).into_iter().map(|height| format!("\\{}{{{}}}", drawn.name, length(height))));
    points_line(points).into_iter().chain(spaces).collect::<Vec<_>>().join("\n")
}

/// The same without commands of its own.
pub(crate) fn spelled_out(answer: &AnswerSpace) -> String {
    let command = macro_of(answer.form);
    let spaces = command
        .iter()
        .flat_map(|drawn| heights(answer).into_iter().map(|height| drawn.body.replace("#1", &length(height))));
    spaces.collect::<Vec<_>>().join("\n")
}
