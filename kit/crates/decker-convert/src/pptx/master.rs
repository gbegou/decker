//! The slide master, the layouts and the theme part.
//!
//! PowerPoint's file has one slide master here, made from decker's first theme: its
//! background, its elements, its placeholders (the style of each kind of text), and its
//! fonts and colors, which go in the theme part (`theme1.xml`: `a:clrScheme`,
//! `a:fontScheme`) and in the master's text styles (`p:txStyles`). Under it come the
//! layouts:
//!
//! - every layout of the presentation, in order. One of the master's theme says only what
//!   it changes, as in decker; one of another theme is written with that theme's style
//!   folded in ([`Layout::resolved`]), since the file has one master, and so is one whose text has another color,
//!   as the texts of the master would not be read on it;
//! - each theme a slide uses as its layout, under the theme's name;
//! - a blank layout without a name, last, for the slides that use none.
//!
//! A placeholder is a `p:sp` with a `p:ph` that says its kind and its index; a slide's
//! text box that fills it has the same `p:ph`. The kinds are PowerPoint's: `title`,
//! `subtitle` (`subTitle`), `date` (`dt`), `footer` (`ftr`), `number` (`sldNum`), and the
//! body for every other name. The style of its text is the first level of its list style
//! (`a:lvl1pPr`), with only what decker sets.

use decker_doc::Align;
use decker_slides::{
    Colors, ElementKind, Layout, LevelStyle, Placeholder, PlaceholderStyle, Slide, Style, Theme, VerticalAlign,
};
use decker_text::{Paint, Role};

use super::markup::{
    hex, hundredths, slot, solid, spacing, xml, Relations, DRAWING, HEAD, NAMESPACES, OFFICE, OWN_COLORS, TREE_START,
};
use super::{Part, Writer};

/// How the master's colors map to the names text and backgrounds use: as Office's.
const COLOR_MAP: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" \
     accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" \
     hlink=\"hlink\" folHlink=\"folHlink\"/>";

/// The first id of a layout in the master's list: PowerPoint counts them on from the
/// master's id, 2 147 483 648.
const FIRST_LAYOUT_ID: u64 = 2_147_483_649;

/// The levels of a list PowerPoint keeps a style for.
const LEVELS: u8 = 9;

/// The size of text where the theme says none, as in the PDF.
const TEXT_SIZE: f64 = 20.0;

/// The master and the layouts as PowerPoint is given them.
pub(super) struct Plan {
    /// The theme that is the slide master; `None` when the presentation has no theme.
    pub master: Option<Theme>,
    /// The layouts as written: the presentation's, the themes slides use as layouts, and
    /// the blank one, last.
    pub layouts: Vec<Layout>,
}

impl Plan {
    /// The rank of the layout a slide uses: the one of its name, else the blank one.
    pub(super) fn layout_of(&self, slide: &Slide) -> usize {
        let named = slide.attrs.layout.as_deref().filter(|name| !name.is_empty());
        let found = named.and_then(|name| self.layouts.iter().position(|layout| layout.name == name));
        found.unwrap_or(self.layouts.len().saturating_sub(1))
    }
}

/// The `p:ph` of a placeholder of a layout, from its name and its rank in the layout;
/// `None` when the layout has no placeholder of that name.
pub(super) fn placeholder_tag(layout: &Layout, name: &str) -> Option<String> {
    let rank = layout.placeholders.iter().position(|placeholder| placeholder.name == name)?;
    Some(tag(name, rank))
}

/// The `p:ph` of a placeholder of a name, `rank` in its list. The index ties a slide's
/// placeholder to its layout's; the kinds of PowerPoint have the indexes PowerPoint
/// gives them, the bodies come after.
fn tag(name: &str, rank: usize) -> String {
    match name {
        "title" => String::from("<p:ph type=\"title\"/>"),
        "subtitle" => String::from("<p:ph type=\"subTitle\" idx=\"1\"/>"),
        "date" => String::from("<p:ph type=\"dt\" sz=\"half\" idx=\"10\"/>"),
        "footer" => String::from("<p:ph type=\"ftr\" sz=\"quarter\" idx=\"11\"/>"),
        "number" => String::from("<p:ph type=\"sldNum\" sz=\"quarter\" idx=\"12\"/>"),
        _ => format!("<p:ph type=\"body\" idx=\"{}\"/>", 13 + rank),
    }
}

impl Writer<'_> {
    /// The master and the layouts to write.
    pub(super) fn plan(&mut self) -> Plan {
        let presentation = self.presentation;
        let master = presentation.themes().first().cloned();
        let master_name = master.as_ref().map(|theme| theme.name.clone());
        let mut layouts = Vec::new();
        for layout in presentation.layouts() {
            if layout.style != Style::default() {
                self.once(
                    "pptx.layout-style",
                    "PowerPoint layouts cannot change theme fonts and colors: the \
                 layout fonts and colors were left out.",
                );
            }
            layouts.push(self.as_written(layout, master_name.as_deref()));
        }
        // The themes slides use as their layout, each once.
        for slide in presentation.slides() {
            let Some(name) = slide.attrs.layout.as_deref() else { continue };
            if presentation.layout(name).is_some() || layouts.iter().any(|layout| layout.name == name) {
                continue;
            }
            if let Some(theme) = presentation.theme(name) {
                layouts.push(self.as_written(&theme.as_layout(), master_name.as_deref()));
            }
        }
        // A slide without a layout has nothing of a theme.
        let bare = Colors::of(&Style::default(), None).background;
        let background = (self.colors.background != bare).then_some(Paint::Fixed(bare));
        layouts.push(Layout { background, hide_theme_elements: true, ..Layout::default() });
        let mut plan = Plan { master, layouts };
        self.complete(&mut plan);
        plan
    }

    /// Gives each layout the placeholders its slides fill and only its theme has: a slide's placeholder
    /// takes its look from its layout's, and is a title for PowerPoint only through it. The subtitle of a
    /// layout takes its look from its own theme here: PowerPoint would take it from the master's body.
    fn complete(&self, plan: &mut Plan) {
        for slide in self.presentation.slides() {
            let Some(resolved) = self.presentation.layout_of(slide) else { continue };
            let Some(theme) = resolved.theme.as_deref().and_then(|name| self.presentation.theme(name)) else {
                continue;
            };
            let rank = plan.layout_of(slide);
            let Some(layout) = plan.layouts.get_mut(rank).filter(|layout| !layout.name.is_empty()) else { continue };
            for element in &slide.elements {
                let ElementKind::Text(text_box) = &element.kind else { continue };
                let Some(name) = text_box.placeholder.as_deref().filter(|name| !name.is_empty()) else { continue };
                if let (None, Some(own)) = (layout.placeholder(name), theme.placeholder_for(name)) {
                    let rect = own.rect.or(Some(element.attrs.rect));
                    layout.placeholders.push(Placeholder { name: name.to_string(), rect, ..own.clone() });
                }
            }
            for own in layout.placeholders.iter_mut().filter(|own| own.kind() == "subtitle") {
                if let Some(base) = resolved.placeholder(&own.name) {
                    own.style = base.style.clone();
                }
            }
        }
        for layout in &mut plan.layouts {
            self.fit(layout);
        }
    }

    /// Writes the colors of a layout as they are there. What it leaves to the master and would find with
    /// another color is given to its placeholders.
    fn fit(&self, layout: &mut Layout) {
        let look = self.look_named(&layout.name);
        self.keep_read(layout, &look.layout);
        let here = look.colors;
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let text = self.text_apart(&here).map(Paint::Fixed);
        for own in layout.placeholders.iter_mut().filter(|own| own.style.color.is_none()) {
            let of_theme = theme.and_then(|theme| theme.placeholder_for(&own.name)?.style.color);
            own.style.color = match of_theme {
                Some(paint) => Some(self.fitted(&here, paint)).filter(|fitted| *fitted != paint),
                None => text,
            };
        }
        *layout = self.fitted_layout(&here, std::mem::take(layout));
    }

    /// Gives a layout the colors that are read on its background, from the same layout as decker shows it.
    fn keep_read(&self, layout: &mut Layout, shown: &Layout) {
        let usual = self.presentation.layout_named(&layout.name).unwrap_or_default();
        for own in &mut layout.placeholders {
            let color = |of: &Layout| of.placeholder(&own.name).and_then(|one| one.style.color);
            if color(shown) != color(&usual) {
                own.style.color = color(shown);
            }
        }
        for own in &mut layout.elements {
            if let Some(read) = shown.elements.iter().find(|one| one.id == own.id) {
                own.clone_from(read);
            }
        }
    }

    /// A layout as it is written: as it is under the master's theme, with its own theme
    /// folded in otherwise.
    fn as_written(&mut self, layout: &Layout, master: Option<&str>) -> Layout {
        let theme = layout.theme.as_deref().and_then(|name| self.presentation.theme(name));
        let folded = |theme: &Theme| Layout {
            theme: master.map(String::from),
            hide_theme_elements: true,
            ..layout.resolved(Some(theme))
        };
        match theme {
            Some(theme) if Some(theme.name.as_str()) != master => {
                self.once(
                    "pptx.theme",
                    "The PowerPoint file has one slide master, made from the first theme. The \
                 layouts of other themes keep their formatting.",
                );
                folded(theme)
            }
            // The texts of the master would not be read on this layout: it has them itself, in its color.
            Some(theme) if self.is_unlike_master(layout, theme) => folded(theme),
            _ => layout.clone(),
        }
    }

    /// Whether what the theme draws has other colors on a layout than on the master.
    fn is_unlike_master(&self, layout: &Layout, theme: &Theme) -> bool {
        let look = self.look_named(&layout.name);
        let drawn = layout.resolved(Some(theme)).elements;
        self.text_apart(&look.colors).is_some() || look.layout.elements != drawn
    }

    /// The slide master (`slideMaster1.xml`) and its relationships, which name the
    /// layouts and the theme part.
    pub(super) fn master_part(&mut self, plan: &Plan) -> (String, Relations) {
        let theme = plan.master.clone().unwrap_or_default();
        let mut part = Part::new(format!("The theme “{}”", theme.name), None);
        // No slide is on the master alone: its drawings look as on a layout of its theme.
        let of_theme = |layout: &&Layout| layout.theme.as_deref() == Some(theme.name.as_str());
        part.drawn_on.layout = self.presentation.layouts().iter().find(of_theme).map(|layout| layout.name.clone());
        let mut ids = String::new();
        for rank in 0..plan.layouts.len() {
            let id = part.relations.id("slideLayout", &format!("../slideLayouts/slideLayout{}.xml", rank + 1));
            ids.push_str(&format!("<p:sldLayoutId id=\"{}\" r:id=\"{id}\"/>", FIRST_LAYOUT_ID + rank as u64));
        }
        part.relations.id("theme", "../theme/theme1.xml");
        let background = match theme.background {
            // One color is the background color of the file; a gradient is written as it is.
            Some(Paint::Blend(blend)) => background(Some(Paint::Blend(blend))),
            Some(_) => background(Some(Paint::Theme(Role::Background))),
            None => String::from("<p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg>"),
        };
        let (elements, _) = self.shapes(&mut part, &self.constant(&theme.elements), decker_slides::Rect::UNIT, None);
        let placeholders = self.placeholder_shapes(&mut part, &theme.placeholders);
        let xml = format!(
            "{HEAD}<p:sldMaster {NAMESPACES}><p:cSld>{background}{TREE_START}{elements}{placeholders}</p:spTree></p:cSld>\
             {COLOR_MAP}<p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst>{}</p:sldMaster>",
            text_styles(&theme.style)
        );
        (xml, part.relations)
    }

    /// The part of a layout and its relationships.
    pub(super) fn layout_part(&mut self, layout: &Layout) -> (String, Relations) {
        let place = if layout.name.is_empty() {
            String::from("The blank layout")
        } else {
            format!("The layout “{}”", layout.name)
        };
        let mut part = Part::new(place, None);
        part.relations.id("slideMaster", "../slideMasters/slideMaster1.xml");
        part.text = self.text_apart(&self.look_named(&layout.name).colors);
        part.drawn_on.layout = Some(layout.name.clone());
        let (elements, _) = self.shapes(&mut part, &self.constant(&layout.elements), decker_slides::Rect::UNIT, None);
        let placeholders = self.placeholder_shapes(&mut part, &layout.placeholders);
        let mut attributes = String::from(" preserve=\"1\"");
        if layout.hide_theme_elements {
            attributes.push_str(" showMasterSp=\"0\"");
        }
        if layout.name.is_empty() {
            attributes.push_str(" type=\"blank\"");
        }
        let xml = format!(
            "{HEAD}<p:sldLayout {NAMESPACES}{attributes}><p:cSld name=\"{}\">{}{TREE_START}{elements}{placeholders}\
             </p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>",
            xml(&layout.name),
            background(layout.background)
        );
        (xml, part.relations)
    }

    /// The shapes of placeholders: each with its kind, its place when it has one, and the
    /// style of its text.
    fn placeholder_shapes(&mut self, part: &mut Part, placeholders: &[Placeholder]) -> String {
        let mut out = String::new();
        for (rank, placeholder) in placeholders.iter().enumerate() {
            let id = part.next_id();
            let frame = placeholder
                .rect
                .map(|rect| super::markup::frame("a:xfrm", rect, super::markup::Orientation::default()))
                .unwrap_or_default();
            let style = &placeholder.style;
            let anchor = style.vertical.map(|vertical| format!(" anchor=\"{}\"", anchor(vertical))).unwrap_or_default();
            // A slide number shows the number on the layout too, as PowerPoint's.
            let content = if placeholder.kind() == "number" {
                "<a:fld id=\"{B6F5B7C2-0000-4000-8000-000000000000}\" type=\"slidenum\"><a:rPr/><a:t>‹#›</a:t></a:fld>"
            } else {
                ""
            };
            out.push_str(&format!(
                "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>\
                 <p:nvPr>{}</p:nvPr></p:nvSpPr><p:spPr>{frame}</p:spPr><p:txBody><a:bodyPr{anchor}/>\
                 <a:lstStyle>{}</a:lstStyle><a:p>{content}<a:endParaRPr/></a:p></p:txBody></p:sp>",
                xml(&placeholder.name),
                tag(&placeholder.name, rank),
                level_style(style)
            ));
        }
        out
    }

    /// The theme part: the master theme's colors, each in the place of its role (the text and the
    /// background, what is quiet as the second text, the accent and the palette as the six accents),
    /// and its fonts. A theme that chose no color is written with decker's, under decker's name, and one
    /// without fonts with Office's: the importer takes both as no choice.
    pub(super) fn theme_part(&self, theme: Option<&Theme>) -> String {
        let theme = theme.cloned().unwrap_or_default();
        let style = &theme.style;
        // The colors the roles have in the file, those that nobody chose included.
        let chosen = style.accent.is_some() || style.quiet.is_some() || !style.palette.is_empty();
        let color_name = if chosen { theme.name.as_str() } else { OWN_COLORS };
        let colors = self.presentation.look_on(theme.as_layout().resolved(Some(&theme)), None).colors;
        let role = |role: Role| hex(colors.role(role));
        let accents: String = std::iter::once(Role::Accent)
            .chain(Role::ALL.into_iter().filter(|role| role.in_palette().is_some()))
            .map(|own| format!("<a:{name}><a:srgbClr val=\"{}\"/></a:{name}>", role(own), name = slot(own)))
            .collect();
        let (text, behind, quiet) = (role(Role::Text), role(Role::Background), role(Role::Quiet));
        let (font_name, major, minor) = match &style.font {
            Some(font) => (theme.name.clone(), font.clone(), font.clone()),
            None => (OFFICE.to_string(), String::from("Calibri Light"), String::from("Calibri")),
        };
        let font = |tag: &str, face: &str| {
            format!(
                "<a:{tag}><a:latin typeface=\"{}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:{tag}>",
                xml(face)
            )
        };
        format!(
            "{HEAD}<a:theme xmlns:a=\"{DRAWING}\" name=\"{}\"><a:themeElements><a:clrScheme name=\"{}\">\
             <a:dk1><a:srgbClr val=\"{text}\"/></a:dk1><a:lt1><a:srgbClr val=\"{behind}\"/></a:lt1>\
             <a:dk2><a:srgbClr val=\"{quiet}\"/></a:dk2><a:lt2><a:srgbClr val=\"E7E6E6\"/></a:lt2>{accents}\
             <a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink><a:folHlink><a:srgbClr val=\"954F72\"/></a:folHlink>\
             </a:clrScheme><a:fontScheme name=\"{}\">{}{}</a:fontScheme>{FORMATS}</a:themeElements></a:theme>",
            xml(&theme.name),
            xml(color_name),
            xml(&font_name),
            font("majorFont", &major),
            font("minorFont", &minor)
        )
    }
}

/// The fills, lines, effects and backgrounds a theme must list, which decker does not
/// use: the plainest of each.
const FORMATS: &str =
    "<a:fmtScheme name=\"Office\"><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>\
     <a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>\
     </a:fillStyleLst><a:lnStyleLst><a:ln w=\"6350\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>\
     <a:ln w=\"12700\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"19050\"><a:solidFill>\
     <a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/>\
     </a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle>\
     </a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill>\
     <a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>\
     </a:bgFillStyleLst></a:fmtScheme>";

/// The background of a slide, a layout or the master, when it has a color of its own.
pub(super) fn background(color: Option<Paint>) -> String {
    color.map(|color| format!("<p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>", solid(color))).unwrap_or_default()
}

/// Where text sits in its box, as PowerPoint's anchor.
fn anchor(vertical: VerticalAlign) -> &'static str {
    match vertical {
        VerticalAlign::Top => "t",
        VerticalAlign::Middle => "ctr",
        VerticalAlign::Bottom => "b",
    }
}

/// The attributes and the children of the characters of a level of a placeholder (`a:defRPr`): those of the
/// placeholder, but for what the level changes.
fn characters(style: &PlaceholderStyle, level: &LevelStyle) -> (String, String) {
    let mut run = String::new();
    if let Some(size) = level.size.or(style.size) {
        run.push_str(&format!(" sz=\"{}\"", hundredths(size)));
    }
    if let Some(bold) = style.bold {
        run.push_str(if bold { " b=\"1\"" } else { " b=\"0\"" });
    }
    let mut children = level.color.or(style.color).map(solid).unwrap_or_default();
    if let Some(font) = &style.font {
        children.push_str(&format!("<a:latin typeface=\"{}\"/>", xml(font)));
    }
    (run, children)
}

/// The style of a placeholder's text as the first level of a list style: only what the
/// style sets, so that the rest comes from the master as it does in decker.
fn level_style(style: &PlaceholderStyle) -> String {
    let mut attributes = String::new();
    if let Some(align) = style.align {
        let value = match align {
            Align::Left => "l",
            Align::Center => "ctr",
            Align::Right => "r",
        };
        attributes.push_str(&format!(" algn=\"{value}\""));
    }
    let bullet = match style.bullets {
        Some(true) => {
            attributes.push_str(" marL=\"342900\" indent=\"-342900\"");
            super::lists::bullet(style.mark.as_deref().unwrap_or(super::lists::usual_mark(0)))
        }
        Some(false) => String::from("<a:buNone/>"),
        None => String::new(),
    };
    let (run, children) = characters(style, &LevelStyle::default());
    let spaces = spacing(style.line_spacing, style.space_before, style.space_after);
    if attributes.is_empty() && spaces.is_empty() && bullet.is_empty() && run.is_empty() && children.is_empty() {
        return String::new();
    }
    // The deeper levels have the same characters, but for what they change: without them, PowerPoint gives them its
    // own size.
    let deeper = |level: u8| {
        let own = style.level(level);
        let (run, children) = characters(style, &own);
        let bullet = own.mark.filter(|_| style.bullets == Some(true)).map(|mark| super::lists::bullet(&mark));
        let tag = format!("a:lvl{}pPr", level + 1);
        format!("<{tag}>{spaces}{}<a:defRPr{run}>{children}</a:defRPr></{tag}>", bullet.unwrap_or_default())
    };
    let deeper: String = (1..LEVELS).map(deeper).collect();
    format!("<a:lvl1pPr{attributes}>{spaces}{bullet}<a:defRPr{run}>{children}</a:defRPr></a:lvl1pPr>{deeper}")
}

/// The text of the boxes that fill no placeholder and of the tables (`p:defaultTextStyle` of the
/// presentation): the theme's size, or that of the PDF, where PowerPoint's own is 18 points.
pub(super) fn default_text(style: &Style) -> String {
    let size = hundredths(style.size.unwrap_or(TEXT_SIZE));
    let level = |level| {
        format!(
            "<a:lvl{level}pPr><a:defRPr sz=\"{size}\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill>\
             <a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl{level}pPr>"
        )
    };
    format!("<p:defaultTextStyle>{}</p:defaultTextStyle>", (1..=LEVELS).map(level).collect::<String>())
}

/// The master's text styles: the theme's size, color and font for titles, bodies and
/// other text. A theme without a font names the theme part's fonts (`+mj-lt`, `+mn-lt`).
fn text_styles(style: &Style) -> String {
    let level = |theme_font: &str| {
        let size = style.size.map(|size| format!(" sz=\"{}\"", hundredths(size))).unwrap_or_default();
        let color = style.color.map(|_| solid(Paint::Theme(Role::Text))).unwrap_or_default();
        let font = style.font.as_deref().map_or_else(|| theme_font.to_string(), xml);
        let level = |level| {
            format!(
                "<a:lvl{level}pPr><a:defRPr{size}>{color}<a:latin typeface=\"{font}\"/></a:defRPr></a:lvl{level}pPr>"
            )
        };
        (1..=LEVELS).map(level).collect::<String>()
    };
    format!(
        "<p:txStyles><p:titleStyle>{}</p:titleStyle><p:bodyStyle>{}</p:bodyStyle><p:otherStyle>{}</p:otherStyle></p:txStyles>",
        level("+mj-lt"),
        level("+mn-lt"),
        level("+mn-lt")
    )
}
