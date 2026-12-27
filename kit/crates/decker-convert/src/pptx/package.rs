//! The package: every part of the PowerPoint file, the slides' among them, and what ties
//! them.
//!
//! Besides the slides, the master and the layouts (written elsewhere), a PowerPoint file
//! needs:
//!
//! - `[Content_Types].xml`, the type of each part;
//! - `_rels/.rels`, which says where the presentation is, and `docProps/core.xml`, its
//!   title and authors;
//! - `ppt/presentation.xml`, the list of slides by the ids of their relationships, the
//!   size of the slides, and the sections (an extension of PowerPoint 2010);
//! - `presProps.xml`, `viewProps.xml` and `tableStyles.xml`, which PowerPoint expects
//!   even empty;
//! - for notes, a notes master with a theme of its own (`theme2.xml`).

use decker_slides::Presentation;

use super::markup::{emu, xml, Relations, HEAD, NAMESPACES, TREE_START};
use super::Writer;
use crate::docx::package::{Parts, OFFICE_TYPE, RELATIONSHIPS, TYPES};

/// The smallest and largest sides of a slide PowerPoint takes, in points: 1 and 56
/// inches.
const SIDES: (f64, f64) = (72.0, 4032.0);

/// The id of the slide master in the presentation's list, PowerPoint's first.
const MASTER_ID: u64 = 2_147_483_648;

/// The relationship type of the core properties, which is not Office's but the package's.
const CORE_TYPE: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

/// A part and its relationships, by name: `ppt/slides/slide1.xml` and its
/// `ppt/slides/_rels/slide1.xml.rels`.
fn with_relations(parts: &mut Parts, name: &str, xml: String, relations: &Relations) {
    let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
    parts.push((name.to_string(), xml.into_bytes()));
    parts.push((format!("{folder}/_rels/{file}.rels"), relations.part().into_bytes()));
}

impl Writer<'_> {
    /// Leaves out the SVG files that no slide names: those whose figure is only shown on a plate.
    fn leave_unnamed_svgs(&mut self, parts: &Parts) {
        let relations: Vec<_> = parts.iter().filter(|(name, _)| name.ends_with(".rels")).collect();
        for media in &mut self.media {
            let Some(name) = media.svg_name() else { continue };
            let target = format!("/{name}\"");
            if !relations.iter().any(|(_, xml)| String::from_utf8_lossy(xml).contains(&target)) {
                media.svg = None;
            }
        }
    }

    /// Every part of the package.
    pub(super) fn parts(&mut self) -> Parts {
        let presentation = self.presentation;
        let plan = self.plan();
        let mut parts: Parts = Vec::new();
        let mut notes = Vec::new();
        for (rank, slide) in presentation.slides().iter().enumerate() {
            let written = self.slide_part(&plan, rank, slide);
            with_relations(&mut parts, &format!("ppt/slides/slide{}.xml", rank + 1), written.xml, &written.relations);
            if let Some((xml, relations)) = written.notes {
                with_relations(&mut parts, &format!("ppt/notesSlides/notesSlide{}.xml", rank + 1), xml, &relations);
                notes.push(rank + 1);
            }
        }
        let (master, relations) = self.master_part(&plan);
        with_relations(&mut parts, "ppt/slideMasters/slideMaster1.xml", master, &relations);
        for (rank, layout) in plan.layouts.iter().enumerate() {
            let (xml, relations) = self.layout_part(layout);
            with_relations(&mut parts, &format!("ppt/slideLayouts/slideLayout{}.xml", rank + 1), xml, &relations);
        }
        parts.push((String::from("ppt/theme/theme1.xml"), self.theme_part(plan.master.as_ref()).into_bytes()));
        if !notes.is_empty() {
            let mut relations = Relations::default();
            relations.id("theme", "../theme/theme2.xml");
            with_relations(&mut parts, "ppt/notesMasters/notesMaster1.xml", notes_master(), &relations);
            parts.push((String::from("ppt/theme/theme2.xml"), self.theme_part(None).into_bytes()));
        }
        let (xml, relations) = self.presentation_part(!notes.is_empty());
        with_relations(&mut parts, "ppt/presentation.xml", xml, &relations);
        parts.push((String::from("ppt/presProps.xml"), format!("{HEAD}<p:presentationPr {NAMESPACES}/>").into_bytes()));
        parts.push((String::from("ppt/viewProps.xml"), format!("{HEAD}<p:viewPr {NAMESPACES}/>").into_bytes()));
        parts.push((
            String::from("ppt/tableStyles.xml"),
            format!(
                "{HEAD}<a:tblStyleLst xmlns:a=\"{}\" def=\"{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}\"/>",
                super::markup::DRAWING
            )
            .into_bytes(),
        ));
        parts.push((String::from("docProps/core.xml"), crate::docx::package::core(&presentation.meta).into_bytes()));
        let mut root = format!("{HEAD}<Relationships xmlns=\"{RELATIONSHIPS}\">");
        root.push_str(&format!(
            "<Relationship Id=\"rId1\" Type=\"{}/officeDocument\" Target=\"ppt/presentation.xml\"/>\
             <Relationship Id=\"rId2\" Type=\"{CORE_TYPE}\" Target=\"docProps/core.xml\"/></Relationships>",
            super::markup::KINDS
        ));
        parts.push((String::from("_rels/.rels"), root.into_bytes()));
        parts.extend(super::charts::parts(std::mem::take(&mut self.charts)));
        self.leave_unnamed_svgs(&parts);
        let types = self.content_types(&parts);
        // `[Content_Types].xml` first, as Office expects; the pictures last.
        parts.insert(0, (String::from("[Content_Types].xml"), types.into_bytes()));
        for media in std::mem::take(&mut self.media) {
            parts.extend(media.files().into_iter().map(|(name, bytes)| (format!("ppt/media/{name}"), bytes)));
        }
        parts
    }

    /// `ppt/presentation.xml` and its relationships: the master, the slides, the notes
    /// master, the size of the slides and the sections.
    fn presentation_part(&mut self, notes: bool) -> (String, Relations) {
        let presentation = self.presentation;
        let mut relations = Relations::default();
        let master = relations.id("slideMaster", "slideMasters/slideMaster1.xml");
        let mut out = format!(
            "{HEAD}<p:presentation {NAMESPACES} saveSubsetFonts=\"1\"><p:sldMasterIdLst>\
             <p:sldMasterId id=\"{MASTER_ID}\" r:id=\"{master}\"/></p:sldMasterIdLst>"
        );
        if notes {
            let id = relations.id("notesMaster", "notesMasters/notesMaster1.xml");
            out.push_str(&format!("<p:notesMasterIdLst><p:notesMasterId r:id=\"{id}\"/></p:notesMasterIdLst>"));
        }
        if !presentation.slides().is_empty() {
            out.push_str("<p:sldIdLst>");
            for rank in 0..presentation.slides().len() {
                let id = relations.id("slide", &format!("slides/slide{}.xml", rank + 1));
                out.push_str(&format!("<p:sldId id=\"{}\" r:id=\"{id}\"/>", slide_id(rank)));
            }
            out.push_str("</p:sldIdLst>");
        }
        relations.id("theme", "theme/theme1.xml");
        relations.id("presProps", "presProps.xml");
        relations.id("viewProps", "viewProps.xml");
        relations.id("tableStyles", "tableStyles.xml");
        let size = presentation.settings.size;
        let style = presentation.themes().first().map(|theme| theme.style.clone()).unwrap_or_default();
        let side = |length: f64| length.clamp(SIDES.0, SIDES.1);
        if side(size.width) != size.width || side(size.height) != size.height {
            self.once("pptx.size", "PowerPoint slides measure 1 to 56 inches a side: the slide size was adjusted.");
        }
        out.push_str(&format!(
            "<p:sldSz cx=\"{}\" cy=\"{}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/>{}{}</p:presentation>",
            emu(side(size.width)),
            emu(side(size.height)),
            super::master::default_text(&style),
            sections(presentation)
        ));
        (out, relations)
    }

    /// `[Content_Types].xml`, from the names of the parts and of the pictures.
    fn content_types(&self, parts: &Parts) -> String {
        let mut out = format!(
            "{HEAD}<Types xmlns=\"{TYPES}\">\
             <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
             <Default Extension=\"xml\" ContentType=\"application/xml\"/>"
        );
        for extension in crate::docx::pictures::extensions(&self.media) {
            let kind = crate::painted::mime(&extension);
            out.push_str(&format!("<Default Extension=\"{extension}\" ContentType=\"{kind}\"/>"));
        }
        if parts.iter().any(|(name, _)| name.ends_with(".xlsx")) {
            out.push_str(&format!("<Default Extension=\"xlsx\" ContentType=\"{OFFICE_TYPE}.spreadsheetml.sheet\"/>"));
        }
        for (name, _) in parts {
            if let Some(kind) = part_type(name) {
                out.push_str(&format!("<Override PartName=\"/{name}\" ContentType=\"{kind}\"/>"));
            }
        }
        out.push_str("</Types>");
        out
    }
}

/// The type of a part, by its name; `None` for relationships, which have their default.
fn part_type(name: &str) -> Option<String> {
    let presentation = "presentationml";
    let kind = if name == "ppt/presentation.xml" {
        format!("{presentation}.presentation.main")
    } else if name == "docProps/core.xml" {
        return Some(String::from("application/vnd.openxmlformats-package.core-properties+xml"));
    } else if name.starts_with("ppt/theme/") {
        String::from("theme")
    } else if name.starts_with("ppt/charts/") && !name.ends_with(".rels") {
        String::from("drawingml.chart")
    } else if name == "ppt/tableStyles.xml" {
        format!("{presentation}.tableStyles")
    } else if name.ends_with(".rels") || name.ends_with(".xlsx") {
        return None;
    } else {
        // `ppt/slides/slide1.xml` is a `slide`, `ppt/presProps.xml` a `presProps`.
        let file = name.rsplit('/').next().unwrap_or(name).trim_end_matches(".xml");
        format!("{presentation}.{}", file.trim_end_matches(|c: char| c.is_ascii_digit()))
    };
    Some(format!("{OFFICE_TYPE}.{kind}+xml"))
}

/// The id of a slide in the presentation's list: PowerPoint counts from 256.
fn slide_id(rank: usize) -> usize {
    256 + rank
}

/// PowerPoint's sections, an extension of PowerPoint 2010: one for each slide that
/// starts a section, with the slides up to the next. The slides before the first are in
/// a section of their own, named "Default Section" as PowerPoint names it.
fn sections(presentation: &Presentation) -> String {
    let slides = presentation.slides();
    if slides.iter().all(|slide| slide.attrs.section.is_none()) {
        return String::new();
    }
    let mut sections: Vec<(String, Vec<usize>)> = Vec::new();
    for (rank, slide) in slides.iter().enumerate() {
        match (&slide.attrs.section, sections.last_mut()) {
            (Some(name), _) => sections.push((name.clone(), vec![rank])),
            (None, Some((_, ranks))) => ranks.push(rank),
            (None, None) => sections.push((String::from(DEFAULT_SECTION), vec![rank])),
        }
    }
    let mut out = String::from("<p:extLst><p:ext uri=\"{521415D9-36F7-43E2-AB2F-B90AF26B5E84}\"><p14:sectionLst>");
    for (number, (name, ranks)) in sections.iter().enumerate() {
        out.push_str(&format!(
            "<p14:section name=\"{}\" id=\"{{{:08X}-0000-4000-8000-000000000000}}\"><p14:sldIdLst>",
            xml(name),
            0x1000_0000 + number
        ));
        for rank in ranks {
            out.push_str(&format!("<p14:sldId id=\"{}\"/>", slide_id(*rank)));
        }
        out.push_str("</p14:sldIdLst></p14:section>");
    }
    out.push_str("</p14:sectionLst></p:ext></p:extLst>");
    out
}

/// The name PowerPoint gives the section of the slides before any other: the importer
/// takes a first section of this name as no section.
pub(crate) const DEFAULT_SECTION: &str = "Default Section";

/// The notes master: where the picture of the slide and the notes stand on a page of
/// notes.
fn notes_master() -> String {
    format!(
        "{HEAD}<p:notesMaster {NAMESPACES}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef>\
         </p:bg>{TREE_START}<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Slide Image\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" \
         noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\" idx=\"2\"/></p:nvPr></p:nvSpPr>\
         <p:spPr><a:xfrm><a:off x=\"685800\" y=\"1143000\"/><a:ext cx=\"5486400\" cy=\"3086100\"/></a:xfrm>\
         <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id=\"3\" \
         name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/>\
         </p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"685800\" y=\"4400550\"/><a:ext cx=\"5486400\" \
         cy=\"3600450\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/>\
         <a:lstStyle/><a:p><a:endParaRPr/></a:p></p:txBody></p:sp></p:spTree></p:cSld><p:clrMap bg1=\"lt1\" \
         tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" \
         accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>\
         <p:notesStyle><a:lvl1pPr><a:defRPr sz=\"1200\"/></a:lvl1pPr></p:notesStyle></p:notesMaster>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_have_their_types() {
        let kind = |name: &str| part_type(name).unwrap_or_default();
        assert!(kind("ppt/slides/slide12.xml").ends_with("presentationml.slide+xml"));
        assert!(kind("ppt/slideLayouts/slideLayout3.xml").ends_with("presentationml.slideLayout+xml"));
        assert!(kind("ppt/notesSlides/notesSlide1.xml").ends_with("presentationml.notesSlide+xml"));
        assert!(kind("ppt/presentation.xml").ends_with("presentationml.presentation.main+xml"));
        assert!(kind("ppt/theme/theme2.xml").ends_with("officedocument.theme+xml"));
        assert_eq!(part_type("ppt/slides/_rels/slide1.xml.rels"), None);
    }
}
