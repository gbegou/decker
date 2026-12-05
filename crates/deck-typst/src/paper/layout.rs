//! A document's layout as Typst: the set rules that render it, and (to
//! come) its export as a Typst template and its import from one.

use deck_core::paper::Layout;

/// The Typst rules that set a layout up, for the start of the document.
pub fn setup(l: &Layout) -> String {
    let m = &l.margins;
    let mut out = format!(
        "#set page(width: {}pt, height: {}pt, margin: (top: {}pt, bottom: {}pt, left: {}pt, right: {}pt), columns: {}{})\n",
        l.width,
        l.height,
        m.top,
        m.bottom,
        m.left,
        m.right,
        l.columns.max(1),
        if l.page_numbers { ", numbering: \"1\"" } else { "" },
    );
    out.push_str(&format!("#set columns(gutter: {}pt)\n", l.gutter));
    let font = l.font.as_ref().map(|f| format!("font: {f:?}, ")).unwrap_or_default();
    out.push_str(&format!("#set text({font}size: {}pt)\n", l.size));
    out.push_str(&format!(
        "#set par(justify: {}, leading: {}em, first-line-indent: {}pt)\n",
        l.justify, l.leading, l.indent
    ));
    if l.heading_numbers {
        out.push_str("#set heading(numbering: \"1.1\")\n");
    }
    for (k, size) in l.heading_sizes.iter().enumerate() {
        let font = l.heading_font.as_ref().map(|f| format!("font: {f:?}, ")).unwrap_or_default();
        out.push_str(&format!("#show heading.where(level: {}): set text({font}size: {size}pt)\n", k + 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_layout_compiles() {
        let source = format!("{}= A title\nSome text.\n", setup(&Layout::default()));
        let dir = std::env::temp_dir().join(format!("decker-paper-layout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("doc.typ"), source).unwrap();
        let pages = crate::Engine::new().compile_folder(&dir, "doc.typ");
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(pages.map_err(|e| e.to_string()), Ok(1));
    }
}
