//! The calls in a formula: those of notations, and those of the functions of Typst's
//! `math` module (`frac`, `abs`, `bold`, `cancel`…), each with its LaTeX. Matrices,
//! `lr` and the arguments of what is not a function are in `fences.rs`.

use typst_syntax::ast;
use typst_syntax::SyntaxNode;

use super::arguments::Arguments;
use super::converter::Converter;
use super::output::{escape_text, is_delimiter, is_single, notation_command, takes_limits, Out};
use super::symbols::resolve;
use super::tables::accent_commands;
use super::{Arity, MathError};
use crate::math::looks;

impl Converter<'_> {
    /// A call: of a notation, of a function of Typst, or of what is not a function and
    /// keeps its parentheses (`sin(x)`).
    pub(super) fn call(&mut self, node: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let mut children = node.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else {
            return Err(MathError::Formula("a call without arguments".to_string()));
        };
        let name = callee.clone().into_text().to_string();
        let arguments = Arguments::read(&name, arguments)?;
        match (self.notation)(&name) {
            Some(arity) => self.notation_call(&name, arity, &arguments, out),
            None => self.function(&name, &arguments, out),
        }
    }

    /// The call of a notation: one group per argument (`\dd{f}{x}`), or, for a notation
    /// without arguments, the parentheses of the formula (`\velocity(x)`).
    fn notation_call(
        &mut self,
        name: &str,
        arity: Arity,
        arguments: &Arguments,
        out: &mut Out,
    ) -> Result<(), MathError> {
        arguments.allow(name, &[])?;
        match arity {
            Arity::Exactly(0) => {
                out.push(&notation_command(name));
                return self.parenthesized(name, arguments, out);
            }
            Arity::Exactly(count) if count != arguments.positional.len() || !arguments.rows.is_empty() => {
                return Err(MathError::Formula(format!("the notation {name} takes {count} argument(s)")));
            }
            _ => {}
        }
        let mut tex = notation_command(name);
        for argument in &arguments.positional {
            let argument = self.group(argument)?;
            tex.push_str(&format!("{{{}}}", argument.tex));
            out.tall |= argument.tall;
        }
        out.push(&tex);
        Ok(())
    }

    /// The call of one of Typst's functions, or of a name that is not one.
    fn function(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        match name {
            "frac" | "binom" => self.fraction_call(name, arguments, out)?,
            "sqrt" => out.append(self.wrapped(name, arguments, "\\sqrt", &[])?),
            "root" => self.root_call(arguments, out)?,
            "abs" | "norm" | "floor" | "ceil" | "round" => self.fenced_call(name, arguments, out)?,
            "lr" => {
                arguments.allow(name, &["size"])?;
                self.lr(arguments, out)?;
            }
            "mid" => self.mid(arguments, out)?,
            "mat" | "vec" | "cases" => self.table(name, arguments, out)?,
            "op" => self.operator_call(arguments, out)?,
            "limits" | "scripts" | "stretch" => {
                // Without attachments, there is nothing to place.
                arguments.allow(name, &["inline", "size"])?;
                let body = self.group(arguments.one(name)?)?;
                out.append(body);
            }
            "bold" | "upright" | "italic" | "sans" | "mono" | "cal" | "bb" | "frak" | "scr" | "serif" => {
                self.style_call(name, arguments, out)?;
            }
            "display" | "inline" | "script" | "sscript" => self.size_call(name, arguments, out)?,
            "text" => self.color_call(arguments, out)?,
            "underline" => out.append(self.wrapped(name, arguments, "\\underline", &[])?),
            "overline" => out.append(self.wrapped(name, arguments, "\\overline", &[])?),
            "underbrace" | "overbrace" => self.brace_call(name, arguments, out)?,
            "cancel" => self.cancel_call(arguments, out)?,
            "accent" => self.accent_call(arguments, out)?,
            "class" => self.class_call(arguments, out)?,
            "attach" => self.attach_call(arguments, out)?,
            "underbracket" | "overbracket" | "underparen" | "overparen" | "undershell" | "overshell" => {
                return Err(MathError::Formula(format!("{name} has no LaTeX equivalent in amsmath")));
            }
            _ => self.other_call(name, arguments, out)?,
        }
        Ok(())
    }

    /// One argument in a command: `\sqrt{…}`.
    fn wrapped(
        &mut self,
        name: &str,
        arguments: &Arguments,
        command: &str,
        allowed: &[&str],
    ) -> Result<Out, MathError> {
        arguments.allow(name, allowed)?;
        let mut body = self.group(arguments.one(name)?)?;
        body.tex = format!("{command}{{{}}}", body.tex);
        Ok(body)
    }

    /// `frac(a, b)` and `binom(n, k)`; a binomial may have several lower terms.
    fn fraction_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow(name, &["style"])?;
        let (upper, lower) = match arguments.positional.as_slice() {
            [upper, lower @ ..] if !lower.is_empty() && (name == "binom" || lower.len() == 1) => (upper, lower),
            _ => return Err(MathError::Formula(format!("{name} takes 2 arguments"))),
        };
        let upper = self.group(upper)?;
        let lower = self.joined(lower.iter().copied(), ", ")?;
        out.push(&format!("\\{name}{{{}}}{{{}}}", upper.tex, lower.tex));
        out.tall = true;
        Ok(())
    }

    /// `root(3, x)`.
    fn root_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("root", &[])?;
        let (index, radicand) = arguments.two("root")?;
        let (index, radicand) = (self.group(index)?, self.group(radicand)?);
        out.push(&format!("\\sqrt[{}]{{{}}}", index.tex, radicand.tex));
        out.tall |= radicand.tall;
        Ok(())
    }

    /// `abs`, `norm`, `floor`, `ceil` and `round`: delimiters that scale by the rule.
    fn fenced_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow(name, &["size"])?;
        let body = self.group(arguments.one(name)?)?;
        let (open, close) = match name {
            "abs" => ("|", "|"),
            "norm" => ("\\|", "\\|"),
            "floor" => ("\\lfloor", "\\rfloor"),
            "ceil" => ("\\lceil", "\\rceil"),
            _ => ("\\lfloor", "\\rceil"),
        };
        self.fence(open, body, close, false, out);
        Ok(())
    }

    /// `mid(|)`: a delimiter in the middle, which scales with the pair around it.
    fn mid(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("mid", &[])?;
        let body = self.group(arguments.one("mid")?)?;
        if is_delimiter(&body.tex) {
            out.push(&format!("\\middle{}", body.tex));
            out.mid = true;
        } else {
            out.append(body);
        }
        Ok(())
    }

    /// `op("arg max", limits: #true)`: an operator in upright letters.
    fn operator_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("op", &["limits"])?;
        let body = arguments.one("op")?;
        let text = match body.cast::<ast::Str>() {
            // A space would be lost in math mode: a thin one keeps the words apart.
            Some(text) => escape_text(&text.get()).replace(' ', "\\,"),
            None => self.group(body)?.tex,
        };
        let star = if arguments.flag("limits") { "*" } else { "" };
        out.push(&format!("\\operatorname{star}{{{text}}}"));
        Ok(())
    }

    /// The styles of letters: `bold(u)` is `\bm{u}`, `bold("text")` is `\textbf{text}`.
    fn style_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow(name, &[])?;
        let body = arguments.one(name)?;
        let text = match name {
            "bold" => Some("\\textbf"),
            "upright" => Some("\\textup"),
            "italic" => Some("\\textit"),
            "sans" => Some("\\textsf"),
            "mono" => Some("\\texttt"),
            _ => None,
        };
        if let (Some(command), Some(text)) = (text, body.cast::<ast::Str>()) {
            out.push(&format!("{command}{{{}}}", escape_text(&text.get())));
            return Ok(());
        }
        let command = match name {
            "bold" => "\\bm",
            "upright" => "\\mathrm",
            "italic" => "\\mathit",
            "sans" => "\\mathsf",
            "mono" => "\\mathtt",
            "cal" => "\\mathcal",
            "bb" => "\\mathbb",
            "frak" => "\\mathfrak",
            "scr" => {
                self.packages.insert("mathrsfs");
                "\\mathscr"
            }
            // `serif` is the letters of math already.
            _ => "",
        };
        let mut body = self.group(body)?;
        if !command.is_empty() {
            body.tex = format!("{command}{{{}}}", body.tex);
        }
        out.append(body);
        Ok(())
    }

    /// `text(fill: #rgb("c00000"), x)`: a formula in a color.
    fn color_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("text", &["fill"])?;
        let mut body = self.group(arguments.one("text")?)?;
        if let Some((_, value)) = arguments.named.iter().find(|(name, _)| name == "fill") {
            let color = looks::color(value)
                .ok_or_else(|| MathError::Formula("the color of the formula cannot be converted".to_string()))?;
            self.packages.insert("xcolor");
            body.tex = format!("{{\\color[HTML]{{{}}} {}}}", crate::docx::markup::color(color), body.tex);
        }
        out.append(body);
        Ok(())
    }

    /// `display`, `inline`, `script` and `sscript`: the sizes of math.
    fn size_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        let style = match name {
            "display" => "\\displaystyle",
            "inline" => "\\textstyle",
            "script" => "\\scriptstyle",
            _ => "\\scriptscriptstyle",
        };
        arguments.allow(name, &["cramped"])?;
        let mut body = self.group(arguments.one(name)?)?;
        body.tex = format!("{{{style} {}}}", body.tex);
        out.append(body);
        Ok(())
    }

    /// `underbrace` and `overbrace`, with their annotation if any.
    fn brace_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow(name, &[])?;
        let (body, annotation) = match arguments.positional.as_slice() {
            [body] => (body, None),
            [body, annotation] => (body, Some(annotation)),
            _ => return Err(MathError::Formula(format!("{name} takes 1 or 2 arguments"))),
        };
        let mut brace = self.group(body)?;
        brace.tex = format!("\\{name}{{{}}}", brace.tex);
        if let Some(annotation) = annotation {
            let annotation = self.group(annotation)?;
            let side = if name == "underbrace" { '_' } else { '^' };
            brace.tex.push_str(&format!("{side}{{{}}}", annotation.tex));
            brace.tall = true;
        }
        out.append(brace);
        Ok(())
    }

    /// `cancel`, with the package of the same name.
    fn cancel_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        self.packages.insert("cancel");
        let command = if arguments.flag("cross") {
            "\\xcancel"
        } else if arguments.flag("inverted") {
            "\\bcancel"
        } else {
            "\\cancel"
        };
        out.append(self.wrapped("cancel", arguments, command, &["length", "inverted", "cross", "angle", "stroke"])?);
        Ok(())
    }

    /// `accent(x, hat)` and `accent(x, "~")`.
    fn accent_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("accent", &["size", "dotless"])?;
        let (base, accent) = arguments.two("accent")?;
        let value = match accent.cast::<ast::Str>() {
            Some(text) => text.get().to_string(),
            None => resolve(&accent.clone().into_text()).unwrap_or_default().to_string(),
        };
        let Some(commands) = accent_commands(&value) else {
            let accent = accent.clone().into_text();
            return Err(MathError::Formula(format!("the accent {accent} has no LaTeX equivalent")));
        };
        self.accent(commands, base, out)
    }

    /// An accent, wide when its base is more than one symbol.
    fn accent(&mut self, (narrow, wide): (&str, &str), base: &SyntaxNode, out: &mut Out) -> Result<(), MathError> {
        let mut base = self.group(base)?;
        let command = if is_single(&base.tex) { narrow } else { wide };
        base.tex = format!("{command}{{{}}}", base.tex);
        out.append(base);
        Ok(())
    }

    /// `class("relation", plus)`: the spacing of another kind of symbol.
    fn class_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("class", &[])?;
        let (class, body) = arguments.two("class")?;
        let class = class.cast::<ast::Str>().map(|class| class.get().to_string()).unwrap_or_default();
        let command = match class.as_str() {
            "normal" | "unary" | "fence" | "special" | "alphabetic" => "\\mathord",
            "punctuation" => "\\mathpunct",
            "opening" => "\\mathopen",
            "closing" => "\\mathclose",
            "large" => "\\mathop",
            "relation" => "\\mathrel",
            "binary" | "vary" => "\\mathbin",
            _ => return Err(MathError::Formula(format!("class: the class \"{class}\" is unknown"))),
        };
        let mut body = self.group(body)?;
        body.tex = format!("{command}{{{}}}", body.tex);
        out.append(body);
        Ok(())
    }

    /// `attach(Pi, t: alpha, tl: 1)`: the scripts before the base hang on an empty
    /// group, as LaTeX has no scripts on the left.
    fn attach_call(&mut self, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        arguments.allow("attach", &["t", "b", "tl", "bl", "tr", "br"])?;
        let mut base = self.group(arguments.one("attach")?)?;
        let (bottom, top) = (self.side(arguments, ["b", "br"])?, self.side(arguments, ["t", "tr"])?);
        let (before_bottom, before_top) = (self.side(arguments, ["bl", "bl"])?, self.side(arguments, ["tl", "tl"])?);
        let before = scripts(before_bottom, before_top);
        let prefix = if before.is_empty() { String::new() } else { format!("{{}}{before}") };
        base.tex = format!("{prefix}{}{}", base.tex, scripts(bottom, top));
        out.append(base);
        Ok(())
    }

    /// The script of `attach` given by one of two keys, which mean the same in LaTeX
    /// (`t` and `tr`); both at once cannot be said.
    fn side(&mut self, arguments: &Arguments, keys: [&str; 2]) -> Result<Option<String>, MathError> {
        let second = if keys[0] == keys[1] { None } else { arguments.named(keys[1]) };
        match (arguments.named(keys[0]), second) {
            (Some(_), Some(_)) => {
                Err(MathError::Formula(format!("attach: `{}` and `{}` cannot both be converted", keys[0], keys[1])))
            }
            (Some(value), None) | (None, Some(value)) => Ok(Some(self.group(value)?.tex)),
            (None, None) => Ok(None),
        }
    }

    /// The call of a name that is not a function: an accent (`hat(x)`), or a symbol
    /// followed by its parentheses, as in Typst (`sin(x)`, `Gamma(z)`).
    fn other_call(&mut self, name: &str, arguments: &Arguments, out: &mut Out) -> Result<(), MathError> {
        if let Some(commands) = resolve(name).and_then(accent_commands) {
            arguments.allow(name, &["size", "dotless"])?;
            return self.accent(commands, arguments.one(name)?, out);
        }
        self.name(name, out)?;
        self.parenthesized(name, arguments, out)
    }

    /// The base of an attachment when it is `limits(…)` or `scripts(…)`, which decide
    /// where its scripts go.
    pub(super) fn placement(&mut self, base: &SyntaxNode) -> Result<Option<Out>, MathError> {
        if base.kind() != typst_syntax::SyntaxKind::FuncCall || self.is_notation(base) {
            return Ok(None);
        }
        let mut children = base.children();
        let (Some(callee), Some(arguments)) = (children.next(), children.next()) else { return Ok(None) };
        let name = callee.clone().into_text();
        if name != "limits" && name != "scripts" {
            return Ok(None);
        }
        let arguments = Arguments::read(&name, arguments)?;
        arguments.allow(&name, &["inline"])?;
        let mut body = self.group(arguments.one(&name)?)?;
        body.tex = match (name.as_str(), takes_limits(&body.tex)) {
            ("limits", true) => format!("{}\\limits", body.tex),
            ("limits", false) => format!("\\mathop{{{}}}\\limits", body.tex),
            (_, true) => format!("{}\\nolimits", body.tex),
            (_, false) => format!("{{{}}}", body.tex),
        };
        Ok(Some(body))
    }
}

/// `_{…}^{…}`, each part when there is one.
fn scripts(bottom: Option<String>, top: Option<String>) -> String {
    let bottom = bottom.map(|tex| format!("_{{{tex}}}")).unwrap_or_default();
    let top = top.map(|tex| format!("^{{{tex}}}")).unwrap_or_default();
    bottom + &top
}
