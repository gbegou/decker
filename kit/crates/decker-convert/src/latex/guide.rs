//! The two small files that say how to make the PDF: `README.txt` for a person, `latexmkrc` for the program
//! `latexmk`, which Overleaf and most editors run.
//!
//! They are written only when `pdflatex main` twice is not enough: when the document needs LuaLaTeX, or an
//! index, or a nomenclature, which programs of their own sort.

use super::letters::Engine;
use super::Written;

/// The name of the file for a person.
const README: &str = "README.txt";
/// The name of the file for `latexmk`.
const RECIPE: &str = "latexmkrc";

/// The files that go with a LaTeX source, by name; none when there is nothing to say.
pub(super) fn files(written: &Written) -> Vec<(&'static str, String)> {
    let lua = written.engine == Engine::Lua;
    let index = written.tex.contains("\\printindex");
    let symbols = written.tex.contains("\\printnomenclature");
    if !lua && !index && !symbols {
        return Vec::new();
    }
    let program = if lua { "lualatex" } else { "pdflatex" };
    let mut readme = String::from("How to make the PDF\n\n");
    if lua {
        readme.push_str(
            "This document has characters that pdfLaTeX has no font for: compile it with LuaLaTeX.\n\
             In Overleaf: Menu, Compiler, LuaLaTeX. In TeXstudio or TeXShop: nothing to do, the first line of\n\
             main.tex says it. The fonts tried are listed at the start of main.tex.\n\n",
        );
    }
    readme.push_str("With latexmk, which reads the file latexmkrc:\n\n    latexmk main\n\nWithout it:\n\n");
    readme.push_str(&format!("    {program} main\n    bibtex main\n"));
    let mut recipe =
        format!("# Read by latexmk: how to make the PDF of main.tex.\n$pdf_mode = {};\n", 1 + 3 * u8::from(lua));
    if index {
        readme.push_str("    makeindex main\n");
    }
    if symbols {
        readme.push_str("    makeindex main.nlo -s nomencl.ist -o main.nls\n");
        recipe.push_str(
            "# The nomenclature is sorted by makeindex, with the style of the package nomencl.\n\
             add_cus_dep('nlo', 'nls', 0, 'nomenclature');\n\
             sub nomenclature { system(\"makeindex -s nomencl.ist -o \\\"$_[0].nls\\\" \\\"$_[0].nlo\\\"\"); }\n\
             push @generated_exts, 'nlo', 'nls';\n",
        );
    }
    readme.push_str(&format!("    {program} main\n    {program} main\n"));
    vec![(README, readme), (RECIPE, recipe)]
}
