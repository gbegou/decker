//! Charts, as PowerPoint's own (`c:chartSpace` in a `p:graphicFrame`).
//!
//! A chart read from an Office file, or made by the command Chart of decker Stage, is a Typst element whose source has
//! a known form: it is read back (`from_pptx/charts/source.rs`) and written as a chart, with a workbook, so that
//! PowerPoint can change its numbers. Any other drawing goes as a picture (`typst.rs`); so does a chart that is turned,
//! alone or with its group: PowerPoint does not turn charts.
//!
//! The frame keeps the source too, in an extension of decker's: read again, a chart that PowerPoint did not change is
//! the element it was, with the colors of the theme and what the person wrote beside the numbers.

use decker_slides::TypstBox;
use decker_text::{Color, Role};

use super::elements::Placed;
use super::markup::{frame, xml, Orientation};
use super::{Part, Writer};
use crate::from_pptx::charts::{office, OfficeChart};

/// The id of the extension of a frame that holds the source of a chart.
const SOURCE_EXTENSION: &str = "{6D0B6A34-3C5B-4B0E-9A53-1F2C7D9E4A10}";

/// The namespace of what it holds.
pub(crate) const SOURCE_SPACE: &str = "urn:decker:chart-source";

/// The color of a role of the theme, by the name a source gives it.
pub(crate) fn role_named(name: &str) -> Option<Role> {
    Role::ALL.into_iter().find(|role| role.name() == name)
}

impl Writer<'_> {
    /// A Typst element as a chart; `None` when it is not one, or when PowerPoint could not show it as it stands.
    pub(super) fn chart(&mut self, part: &mut Part, placed: &Placed<'_>, typst: &TypstBox) -> Option<String> {
        if part.turned || placed.element.attrs.rotation != 0.0 {
            return None;
        }
        let colors = self.colors_here(part);
        let own_theme = self.presentation.settings.preamble.contains("let theme");
        let role =
            |name: &str| -> Option<Color> { role_named(name).filter(|_| !own_theme).map(|role| colors.role(role)) };
        let ink = (colors.text != self.colors.text).then_some(colors.text);
        self.charts.push(office(&typst.source, &role, ink)?);
        let id = part.relations.id("chart", &format!("../charts/chart{}.xml", self.charts.len()));
        Some(format!(
            "<p:graphicFrame><p:nvGraphicFramePr>{}<p:cNvGraphicFramePr/><p:nvPr><p:extLst><p:ext \
             uri=\"{SOURCE_EXTENSION}\"><source xmlns=\"{SOURCE_SPACE}\">{}</source></p:ext></p:extLst></p:nvPr>\
             </p:nvGraphicFramePr>{}<a:graphic><a:graphicData \
             uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart \
             xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"{id}\"/></a:graphicData></a:graphic>\
             </p:graphicFrame>",
            placed.identity(""),
            xml(&typst.source),
            frame("p:xfrm", placed.rect, Orientation::default()),
        ))
    }
}

/// The parts of the charts of a file: each with its relationships and its workbook.
pub(super) fn parts(charts: Vec<OfficeChart>) -> Vec<(String, Vec<u8>)> {
    let mut parts = Vec::new();
    for (rank, chart) in charts.into_iter().enumerate() {
        let number = rank + 1;
        let workbook = format!("Microsoft_Excel_Sheet{number}.xlsx");
        let mut relations = super::markup::Relations::default();
        relations.id("package", &format!("../embeddings/{workbook}"));
        parts.push((format!("ppt/charts/chart{number}.xml"), chart.part.into_bytes()));
        parts.push((format!("ppt/charts/_rels/chart{number}.xml.rels"), relations.part().into_bytes()));
        parts.push((format!("ppt/embeddings/{workbook}"), chart.workbook));
    }
    parts
}
