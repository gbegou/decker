//! Slide masters as themes, layouts as layouts, and their placeholders.
//!
//! A master (`ppt/slideMasters/slideMasterN.xml`) is read as a theme named after its
//! theme part (`a:theme name`): the colors of the theme part (`a:clrScheme`, the accents
//! as the palette), the size, color and font of the master's text styles (`p:txStyles`,
//! its "other" text), the background, the shapes and the placeholders.
//!
//! A placeholder is a shape with `p:ph`, of a kind (`title`, `body`, `dt`…) and an index
//! that ties the slides' placeholders to it. decker's export names it with decker's name
//! (`body1`); a file of PowerPoint names it its own way (`Title 1`), and the placeholder is
//! named after its kind. The style of its text is the first level of its list style,
//! over the master's text style of its kind.
//!
//! A theme that chose no colors or fonts is written by decker's export with Office's,
//! under Office's name: what is named so is not taken as a choice, but for the fonts of a file
//! made by PowerPoint ([`chooses_fonts`]). Two layouts the export
//! adds are not layouts of the presentation: a theme a slide used as its layout (named
//! as the theme) and the blank layout without a name.

use decker_doc::Align;
use decker_slides::{
    Colors, Element, Layout, LevelStyle, Placeholder, PlaceholderStyle, Rect, Style, Theme, VerticalAlign,
    DEFAULT_QUIET, WHITE,
};
use decker_text::{Color, Paint, Role};
use roxmltree::Node;

use super::insets::Insets;
use super::lists::mark;
use super::shapes::Space;
use super::spaces::Levels;
use super::xml::{child, children, descendant, number, on, relation, Scheme, A, P};
use super::{Reader, Sheet};
use crate::pptx::lists::usual_mark;
use crate::pptx::markup::{OFFICE, OWN_COLORS};

/// A placeholder as the slides find it: by its kind and index, with its decker name,
/// where it stands and the style of its text, the master's under the layout's.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    /// PowerPoint's kind: `title`, `subTitle`, `dt`, `ftr`, `sldNum`, or `body` for any
    /// other (a centered title is a `title`).
    pub kind: String,
    /// Its index, 0 for none.
    pub index: u32,
    /// Its name in decker.
    pub name: String,
    /// Where it stands, in points.
    pub rect: Option<Rect>,
    /// The style of its text.
    pub style: PlaceholderStyle,
    /// Whether its text is written from the right, when it says (`rtl`).
    pub rtl: Option<bool>,
    /// The room around its paragraphs, by level.
    pub spaces: Levels,
    /// The room between its sides and its text, when it says (see [`Insets`]).
    pub insets: Insets,
    /// Whether its text shrinks to fit, when it says.
    pub shrinks: Option<bool>,
}

impl Spot {
    /// The placeholder of decker it is.
    fn placeholder(&self) -> Placeholder {
        Placeholder { name: self.name.clone(), rect: self.rect, style: self.style.clone(), ..Placeholder::default() }
    }
}

/// A master read: the theme it is, its colors, and its placeholders.
#[derive(Debug, Clone)]
pub(super) struct Master {
    /// The name of the theme.
    pub theme: String,
    /// The colors of its theme part.
    pub scheme: Scheme,
    /// The name of that part.
    pub part: String,
    /// Its placeholders.
    pub spots: Vec<Spot>,
    /// The size of its other text, in points.
    pub size: Option<f64>,
}

/// The names a layout or a slide gives the colors of the theme in the place of its master's
/// (`p:clrMapOvr`): a light design has a dark layout so.
pub(super) fn mapping<'a, 'input>(root: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    child(child(root, P, "clrMapOvr")?, A, "overrideClrMapping")
}

/// A layout part read: the layout its slides use, and the placeholders their own take
/// from.
#[derive(Debug, Clone, Default)]
pub(super) struct LayoutPart {
    /// The name of the layout (or theme) slides on it use; `None` for the blank layout
    /// of decker's export.
    pub layout: Option<String>,
    /// The theme part of its master.
    pub theme_part: String,
    /// Its placeholders, with what they leave unset taken from the master's.
    pub spots: Vec<Spot>,
    /// The colors of its slides: the master's, under the names it gives them.
    pub scheme: Scheme,
    /// The placeholders of its master, in those colors.
    pub fallback: Vec<Spot>,
}

/// The fonts of a theme part, and whether they are Office's (no choice).
#[derive(Debug, Clone, Default)]
struct Fonts {
    /// The font of headings (`+mj-lt`).
    major: Option<String>,
    /// The font of the rest (`+mn-lt`).
    minor: Option<String>,
}

/// What a theme part gives: its name, its colors and its fonts, and the palette chosen.
#[derive(Debug, Clone, Default)]
struct ThemePart {
    /// The name of the theme.
    name: String,
    /// Its twelve colors.
    scheme: Scheme,
    /// The accent chosen, and what is quiet; `None` when the theme has Office's colors or decker's.
    accent: Option<Color>,
    /// The second color of text, which decker keeps for what is said quietly.
    quiet: Option<Color>,
    /// The other accents chosen.
    palette: Vec<Color>,
    /// The fonts chosen.
    fonts: Fonts,
}

/// The master's text styles: the first level of each, title, body and other text.
#[derive(Debug, Clone, Default)]
struct TextStyles {
    /// For titles.
    title: PlaceholderStyle,
    /// For bodies and subtitles.
    body: PlaceholderStyle,
    /// For the rest: the theme's own size, color and font.
    other: PlaceholderStyle,
    /// Whether the text of each is written from the right, when they say.
    rtl: [Option<bool>; 3],
    /// The room around the paragraphs of each, by level.
    spaces: [Levels; 3],
}

impl TextStyles {
    /// The style of a kind of placeholder (see [`kind_of`]).
    fn of(&self, kind: &str) -> &PlaceholderStyle {
        match kind {
            "title" => &self.title,
            "body" | "subTitle" => &self.body,
            _ => &self.other,
        }
    }

    /// The room around the paragraphs of a kind of placeholder.
    fn spaces(&self, kind: &str) -> Levels {
        let [title, body, other] = self.spaces;
        match kind {
            "title" => title,
            "body" | "subTitle" => body,
            _ => other,
        }
    }

    /// Whether the text of a kind of placeholder is written from the right.
    fn rtl(&self, kind: &str) -> Option<bool> {
        let [title, body, other] = self.rtl;
        match kind {
            "title" => title,
            "body" | "subTitle" => body,
            _ => other,
        }
    }
}

/// The placeholder of a layout, with the place and the look of the master's of its kind where it says none.
fn over_master(spot: &Spot, of_master: &[Spot], usual: Option<f64>) -> Spot {
    let mut spot = match of_master.iter().find(|base| base.kind == spot.kind) {
        Some(base) => Spot {
            rect: spot.rect.or(base.rect),
            style: spot.style.over(&base.style),
            rtl: spot.rtl.or(base.rtl),
            insets: spot.insets.over(base.insets),
            shrinks: spot.shrinks.or(base.shrinks),
            spaces: spot.spaces.over(base.spaces),
            ..spot.clone()
        },
        None => spot.clone(),
    };
    spot.spaces.settle(&mut spot.style, usual);
    spot
}

impl Reader<'_> {
    /// A slide master, as a theme with its elements and placeholders, then its layouts.
    pub(super) fn master_part(&mut self, part: &str) {
        let place = format!("The master {part}");
        let Some(text) = self.text_of(part, &place) else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let root = tree.root_element();
        let relationships = self.package.relationships(part);
        let theme_part = relationships.values().find(|found| found.kind == "theme").map(|found| found.target.clone());
        let theme_name = theme_part.unwrap_or_default();
        let mut theme_part = if theme_name.is_empty() { ThemePart::default() } else { self.theme_part(&theme_name) };
        if let Some(map) = child(root, P, "clrMap") {
            theme_part.scheme.map_as(map);
        }
        let styles = text_styles(root, &theme_part.scheme);
        // The master as a theme: its colors and fonts, its background, its placeholders, its elements.
        let mut theme = Theme { name: self.unique_theme(&theme_part.name), ..Theme::default() };
        theme.style = theme_style(&styles.other, &theme_part);
        let slide_node = child(root, P, "cSld");
        let mut sheet = Sheet { place, relationships, scheme: theme_part.scheme.clone(), ..Sheet::default() };
        sheet.theme_part.clone_from(&theme_name);
        // White is what slides have anyway.
        theme.background = self.background(&sheet, slide_node).filter(|behind| *behind != Paint::Fixed(WHITE));
        // From here on the colors of the theme are the roles they have in it.
        theme_part.scheme.roles = Some(Colors::of(&theme.style, Some(&theme)));
        let styles = text_styles(root, &theme_part.scheme);
        sheet.scheme = theme_part.scheme.clone();
        let (mut spots, others) = self.spots(&sheet, slide_node, true);
        with_room(&mut spots);
        let spots_whole = whole(spots.clone(), &styles);
        for (spot, whole) in spots.iter().zip(&spots_whole) {
            let base = styles.of(&spot.kind);
            let own = spot.placeholder();
            let mut style = own.style.over(&minus(base, &theme.style));
            spaced(&mut style, &whole.style, &PlaceholderStyle::default());
            theme.placeholders.push(Placeholder { style, ..own });
        }
        theme.elements = self.elements_of(&sheet, slide_node, &others);
        let name = theme.name.clone();
        self.presentation.push_theme(theme);
        let master = Master {
            theme: name,
            scheme: theme_part.scheme,
            part: theme_name,
            spots: spots_whole,
            size: styles.other.size,
        };
        self.masters.insert(part.to_string(), master);
        // The layouts come after: each one is read over its master.
        let layouts = child(root, P, "sldLayoutIdLst").into_iter().flat_map(|list| children(list, P, "sldLayoutId"));
        let targets: Vec<String> = layouts
            .filter_map(|layout| relation(layout, "id").and_then(|id| sheet.relationships.get(id)))
            .map(|found| found.target.clone())
            .collect();
        for target in targets {
            self.layout_part(&target, part);
        }
    }

    /// The placeholders of a layout as it says them, and its other elements. Their texts keep to the insets of the
    /// master's.
    fn spots_of_a_layout<'a, 'input>(
        &mut self,
        sheet: &Sheet,
        tree_node: Option<Node<'a, 'input>>,
        of_master: &[Spot],
    ) -> (Vec<Spot>, Vec<Node<'a, 'input>>) {
        let (mut own, others) = self.spots(sheet, tree_node, false);
        for spot in &mut own {
            let base = of_master.iter().find(|base| base.kind == spot.kind);
            spot.insets = spot.insets.over(base.map(|base| base.insets).unwrap_or_default());
            spot.rect = spot.rect.map(|rect| spot.insets.outside(rect, &Space::SLIDE));
        }
        // A subtitle looks as the texts of the master, which has none of its own.
        let has_subtitle = of_master.iter().any(|base| base.kind == "subTitle");
        if let Some(base) = of_master.iter().find(|base| base.kind == "body" && !has_subtitle) {
            for spot in own.iter_mut().filter(|spot| spot.kind == "subTitle") {
                spot.style = spot.style.over(&base.style);
                spot.spaces = spot.spaces.over(base.spaces);
                spot.shrinks = spot.shrinks.or(base.shrinks);
            }
        }
        (own, others)
    }

    /// A layout part, as a layout of its master's theme (or as the theme or the blank
    /// layout decker's export adds).
    fn layout_part(&mut self, part: &str, master_part: &str) {
        let Some(mut master) = self.masters.get(master_part).cloned() else { return };
        let Some(text) = self.text_of(part, &format!("The layout {part}")) else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return };
        let root = tree.root_element();
        let tree_node = child(root, P, "cSld");
        let name = tree_node.and_then(|node| node.attribute("name")).unwrap_or_default().to_string();
        let mut sheet = Sheet {
            place: format!("The layout “{name}”"),
            relationships: self.package.relationships(part),
            scheme: master.scheme.clone(),
            theme_part: master.part.clone(),
            ..Sheet::default()
        };
        let names = mapping(root);
        let mut style = Style::default();
        let mut behind = None;
        if let Some(names) = names {
            style.color = sheet.scheme.rename(names);
            (master.spots, behind) = self.master_again(&sheet, master_part);
        }
        sheet.placeholders.clone_from(&master.spots);
        let (mut own, others) = self.spots_of_a_layout(&sheet, tree_node, &master.spots);
        // Where the layout says nothing, its placeholders stand and look as the master's.
        let spots: Vec<Spot> = own.iter().map(|spot| over_master(spot, &master.spots, master.size)).collect();
        for (spot, whole) in own.iter_mut().zip(&spots) {
            let base = master.spots.iter().find(|base| base.kind == spot.kind).map(|base| base.style.clone());
            // What the layout says again of the master is kept, as a size is.
            let base = spot.spaces.unsaid(base.unwrap_or_default());
            spaced(&mut spot.style, &whole.style, &base);
        }
        // The theme has the colors of the master's names: under others, the layout says them itself.
        if names.is_some() {
            for (spot, whole) in own.iter_mut().zip(&spots) {
                spot.style.color = whole.style.color.or(Some(Paint::Theme(Role::Text)));
            }
        }
        let blank = name.is_empty() && root.attribute("type") == Some("blank");
        let used_as = if blank {
            None
        } else if self.presentation.theme(&name).is_some() {
            Some(name.clone())
        } else {
            let mut layout = Layout {
                name: self.unique_layout(&name),
                theme: Some(master.theme.clone()),
                style,
                background: self.background(&sheet, tree_node).or(behind),
                hide_theme_elements: on(root, "showMasterSp") == Some(false),
                ..Layout::default()
            };
            layout.placeholders = own.iter().map(Spot::placeholder).collect();
            layout.elements = self.elements_of(&sheet, tree_node, &others);
            let is_picture = layout.elements.first().is_some_and(|first| self.behind.contains(&first.id));
            let has_own = is_picture || layout.background.is_some();
            self.settle_background(&mut layout, has_own);
            let name = layout.name.clone();
            self.presentation.push_layout(layout);
            Some(name)
        };
        let (scheme, fallback) = (sheet.scheme, master.spots);
        let read = LayoutPart { layout: used_as, theme_part: master.part, spots, scheme, fallback };
        self.layouts.insert(part.to_string(), read);
    }

    /// The placeholders of a master, with their whole style, and its background, in the colors of a layout that
    /// names them otherwise.
    fn master_again(&mut self, sheet: &Sheet, master_part: &str) -> (Vec<Spot>, Option<Paint>) {
        let Some(text) = self.package.text(master_part) else { return Default::default() };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return Default::default() };
        let root = tree.root_element();
        let slide_node = child(root, P, "cSld");
        let (mut spots, _) = self.spots(sheet, slide_node, true);
        with_room(&mut spots);
        (whole(spots, &text_styles(root, &sheet.scheme)), self.background(sheet, slide_node))
    }

    /// The placeholders of a master's or a layout's shapes, and the other shapes.
    /// `master` says which: a master names its bodies `body`, a layout `body1`.
    fn spots<'a, 'input>(
        &mut self,
        sheet: &Sheet,
        tree_node: Option<Node<'a, 'input>>,
        master: bool,
    ) -> (Vec<Spot>, Vec<Node<'a, 'input>>) {
        let mut spots = Vec::new();
        let mut others = Vec::new();
        let Some(shapes) = tree_node.and_then(|node| child(node, P, "spTree")) else { return (spots, others) };
        let mut bodies = 0;
        for node in super::xml::elements(shapes) {
            let ph = placeholder_of(node);
            let Some(ph) = ph.filter(|_| super::xml::is(node, P, "sp")) else {
                others.push(node);
                continue;
            };
            let (kind, index) = kind_of(ph);
            let own_name = child(node, P, "nvSpPr").and_then(|names| child(names, P, "cNvPr"));
            let own_name = own_name.and_then(|names| names.attribute("name")).unwrap_or_default();
            let name = spot_name(&kind, own_name, &mut bodies, master);
            let properties = child(node, P, "spPr");
            let rect = properties
                .and_then(|properties| child(properties, A, "xfrm"))
                .map(|xfrm| super::shapes::frame(xfrm, &Space::SLIDE).0);
            let mut style = child(node, P, "txBody").map(|body| body_style(body, &sheet.scheme)).unwrap_or_default();
            if style.font.as_deref().is_some_and(|font| font.starts_with('+')) {
                style.font = None;
            }
            let rtl = child(node, P, "txBody").and_then(|body| written_from_the_right(child(body, A, "lstStyle")));
            let insets = child(node, P, "txBody").map(Insets::of).unwrap_or_default();
            let shrinks = child(node, P, "txBody").and_then(super::fitted::shrinks);
            let spaces = Levels::of(child(node, P, "txBody").and_then(|body| child(body, A, "lstStyle")));
            spots.push(Spot { kind, index, name, rect, style, rtl, spaces, insets, shrinks });
        }
        (spots, others)
    }

    /// The elements of a master or a layout, made with ids: the picture of its background, then its shapes.
    fn elements_of(&mut self, sheet: &Sheet, tree_node: Option<Node<'_, '_>>, nodes: &[Node<'_, '_>]) -> Vec<Element> {
        let mut elements: Vec<Element> = self.behind_all(sheet, tree_node).into_iter().collect();
        let read = self.shapes(sheet, nodes, &Space::SLIDE);
        elements.extend(read.into_iter().map(|one| self.presentation.new_element(one.attrs, one.kind)));
        elements
    }

    /// A theme part: its name, its colors, the accents chosen and the fonts chosen.
    fn theme_part(&mut self, part: &str) -> ThemePart {
        let Some(text) = self.text_of(part, &format!("The theme {part}")) else { return ThemePart::default() };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return ThemePart::default() };
        let root = tree.root_element();
        let mut found =
            ThemePart { name: root.attribute("name").unwrap_or("Theme").to_string(), ..ThemePart::default() };
        if let Some(colors) = descendant(root, A, "clrScheme") {
            found.scheme = Scheme::read(colors);
            if !matches!(colors.attribute("name"), Some(OFFICE | OWN_COLORS)) {
                found.accent = found.scheme.named("accent1");
                found.quiet = found.scheme.named("dk2").filter(|quiet| *quiet != DEFAULT_QUIET);
                found.palette = palette(&found.scheme);
            }
        }
        if let Some(fonts) = descendant(root, A, "fontScheme").filter(|fonts| chooses_fonts(*fonts)) {
            let face = |tag: &str| {
                let latin = child(child(fonts, A, tag)?, A, "latin")?;
                latin.attribute("typeface").filter(|face| !face.is_empty()).map(String::from)
            };
            found.fonts = Fonts { major: face("majorFont"), minor: face("minorFont") };
        }
        found
    }

    /// A name for a theme that no theme has yet.
    fn unique_theme(&self, name: &str) -> String {
        let name = if name.is_empty() { "Theme" } else { name };
        unique(name, |candidate| self.presentation.theme(candidate).is_some())
    }

    /// A name for a layout that no layout has yet.
    pub(super) fn unique_layout(&self, name: &str) -> String {
        let name = if name.is_empty() { "Layout" } else { name };
        unique(name, |candidate| self.presentation.layout(candidate).is_some())
    }
}

/// Gives a style the room around the paragraphs that `whole` has and `base` has not.
fn spaced(style: &mut PlaceholderStyle, whole: &PlaceholderStyle, base: &PlaceholderStyle) {
    let other = |own: Option<f64>, base: Option<f64>| own.filter(|own| Some(*own) != base);
    style.space_before = other(whole.space_before, base.space_before);
    style.space_after = other(whole.space_after, base.space_after);
    style.line_spacing = other(whole.line_spacing, base.line_spacing);
}

/// Gives the placeholders of a master the place that puts their text where PowerPoint does.
fn with_room(spots: &mut [Spot]) {
    for spot in spots {
        spot.rect = spot.rect.map(|rect| spot.insets.outside(rect, &Space::SLIDE));
    }
}

/// The placeholders of a master as its layouts and slides look for them, with their whole style.
fn whole(spots: Vec<Spot>, styles: &TextStyles) -> Vec<Spot> {
    let whole = |spot: Spot| {
        let mut style = spot.style.over(styles.of(&spot.kind));
        // "The font of the headings", "of the rest": that of the theme, which needs no name.
        style.font = style.font.filter(|font| !font.starts_with('+'));
        let spaces = spot.spaces.over(styles.spaces(&spot.kind));
        spaces.settle(&mut style, styles.other.size);
        Spot { style, spaces, rtl: spot.rtl.or(styles.rtl(&spot.kind)), ..spot }
    };
    spots.into_iter().map(whole).collect()
}

/// `name`, or `name 2`, `name 3`… when it is taken.
fn unique(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut candidate = name.to_string();
    let mut rank = 1;
    while taken(&candidate) {
        rank += 1;
        candidate = format!("{name} {rank}");
    }
    candidate
}

/// The palette of a theme's colors: the accents after the first. The last ones equal to the first are
/// left out, as decker's export fills the places of a shorter palette with it.
fn palette(scheme: &Scheme) -> Vec<Color> {
    let mut others: Vec<Color> = (2..=6).filter_map(|rank| scheme.named(&format!("accent{rank}"))).collect();
    while others.last().is_some_and(|last| Some(*last) == scheme.named("accent1")) {
        others.pop();
    }
    others
}

/// The `p:ph` of a shape, if it is a placeholder.
pub(super) fn placeholder_of<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let names =
        node.children().find(|candidate| candidate.is_element() && candidate.tag_name().name().starts_with("nv"))?;
    child(child(names, P, "nvPr")?, P, "ph")
}

/// The kind and index of a placeholder (`p:ph`): a centered title is a title, and every
/// kind decker does not name (content, picture, table…) a body.
pub(super) fn kind_of(ph: Node<'_, '_>) -> (String, u32) {
    let kind = match ph.attribute("type").unwrap_or("body") {
        "title" | "ctrTitle" => "title",
        kind @ ("subTitle" | "dt" | "ftr" | "sldNum") => kind,
        _ => "body",
    };
    let index = ph.attribute("idx").and_then(|index| index.parse().ok()).unwrap_or(0);
    (kind.to_string(), index)
}

/// The decker name of a placeholder: its own when it is one decker gives (lower-case
/// letters, then digits), else from its kind; `bodies` counts the bodies so far.
fn spot_name(kind: &str, own: &str, bodies: &mut usize, master: bool) -> String {
    let letters = own.trim_end_matches(|c: char| c.is_ascii_digit());
    if !letters.is_empty() && letters.chars().all(|c| c.is_ascii_lowercase()) {
        return own.to_string();
    }
    match kind {
        "title" => String::from("title"),
        "subTitle" => String::from("subtitle"),
        "dt" => String::from("date"),
        "ftr" => String::from("footer"),
        "sldNum" => String::from("number"),
        _ => {
            *bodies += 1;
            match (master, *bodies) {
                (true, 1) => String::from("body"),
                (_, rank) => format!("body{rank}"),
            }
        }
    }
}

/// The style of a body's text: its list style, and where it sits.
pub(super) fn body_style(body: Node<'_, '_>, scheme: &Scheme) -> PlaceholderStyle {
    let mut style = child(body, A, "lstStyle").map(|list| list_style(list, scheme)).unwrap_or_default();
    let anchor = child(body, A, "bodyPr").and_then(|properties| properties.attribute("anchor"));
    style.vertical = anchor.map(vertical);
    style
}

/// Where text sits in its box, from PowerPoint's anchor.
pub(super) fn vertical(anchor: &str) -> VerticalAlign {
    match anchor {
        "ctr" => VerticalAlign::Middle,
        "b" => VerticalAlign::Bottom,
        _ => VerticalAlign::Top,
    }
}

/// An alignment of PowerPoint's (`algn`).
pub(super) fn align(value: &str) -> Align {
    match value {
        "ctr" => Align::Center,
        "r" => Align::Right,
        _ => Align::Left,
    }
}

/// The alignment a list style gives its first level.
pub(super) fn aligned(list: Option<Node<'_, '_>>) -> Option<Align> {
    child(list?, A, "lvl1pPr")?.attribute("algn").map(align)
}

/// Whether a list style has its first level written from the right to the left; `None` when it does not say.
pub(super) fn written_from_the_right(list: Option<Node<'_, '_>>) -> Option<bool> {
    on(child(list?, A, "lvl1pPr")?, "rtl")
}

/// The style a level of a list style gives (`a:lvl1pPr`): alignment, bullets, and the
/// size, boldness, color and font of its characters (`a:defRPr`). A font that names the
/// theme's (`+mn-lt`) is kept as written, for the caller to resolve.
fn level_style(level: Node<'_, '_>, scheme: &Scheme) -> PlaceholderStyle {
    let mut style = PlaceholderStyle { align: level.attribute("algn").map(align), ..PlaceholderStyle::default() };
    for bullet in level.children().filter(Node::is_element) {
        match bullet.tag_name().name() {
            "buChar" | "buAutoNum" | "buBlip" => {
                style.bullets = Some(true);
                style.mark = mark(level);
            }
            "buNone" => style.bullets = Some(false),
            _ => {}
        }
    }
    if let Some(run) = child(level, A, "defRPr") {
        style.size = number(run, "sz").map(|size| size / 100.0);
        style.bold = on(run, "b");
        style.color = child(run, A, "solidFill").and_then(|fill| scheme.paint_in(fill));
        style.font = child(run, A, "latin").and_then(|latin| latin.attribute("typeface")).map(String::from);
    }
    style
}

/// How many levels of a list are read: as many as PowerPoint shows in the placeholders of its layouts.
const LEVELS: u8 = 5;

/// The style of a list style: that of its first level, and what the deeper ones change in it.
fn list_style(list: Node<'_, '_>, scheme: &Scheme) -> PlaceholderStyle {
    let level = |rank: u8| child(list, A, &format!("lvl{rank}pPr")).map(|level| level_style(level, scheme));
    let mut style = level(1).unwrap_or_default();
    for rank in 2..=LEVELS {
        let own = level(rank).unwrap_or_default();
        // A level without a sign, in a list that has them, is text under a point.
        let bare = (own.bullets == Some(false) && style.bullets == Some(true)).then(String::new);
        let look = LevelStyle {
            size: own.size.filter(|size| Some(*size) != style.size),
            color: own.color.filter(|color| Some(*color) != style.color),
            mark: own.mark.or(bare),
        };
        style.levels.push(look);
    }
    while style.levels.last().is_some_and(|last| *last == LevelStyle::default()) {
        style.levels.pop();
    }
    // The usual sign is no choice.
    style.mark = style.mark.filter(|mark| mark != usual_mark(0));
    style
}

/// The master's text styles.
fn text_styles(root: Node<'_, '_>, scheme: &Scheme) -> TextStyles {
    let Some(styles) = child(root, P, "txStyles") else { return TextStyles::default() };
    let first = |tag: &str| child(styles, P, tag).map(|style| list_style(style, scheme)).unwrap_or_default();
    TextStyles {
        title: first("titleStyle"),
        body: first("bodyStyle"),
        other: first("otherStyle"),
        rtl: ["titleStyle", "bodyStyle", "otherStyle"].map(|tag| written_from_the_right(child(styles, P, tag))),
        spaces: ["titleStyle", "bodyStyle", "otherStyle"].map(|tag| Levels::of(child(styles, P, tag))),
    }
}

/// Whether a font scheme says the fonts of a talk. Office's own, Calibri, does too in a file of
/// PowerPoint, which gives fonts for other scripts with it: without its name the talk would be
/// shown in another. decker's export writes Office's alone, for a theme that chose no font.
fn chooses_fonts(scheme: Node<'_, '_>) -> bool {
    scheme.attribute("name") != Some(OFFICE) || descendant(scheme, A, "font").is_some()
}

/// The theme's style: the size, color and font of the master's other text, with a font
/// that names the theme part's taken from it, and the accents chosen.
fn theme_style(other: &PlaceholderStyle, theme: &ThemePart) -> Style {
    let font = match other.font.as_deref() {
        Some("+mj-lt") => theme.fonts.major.clone(),
        Some(font) if font.starts_with('+') => theme.fonts.minor.clone(),
        Some(font) => Some(font.to_string()),
        None => theme.fonts.minor.clone(),
    };
    Style {
        font,
        size: other.size,
        color: other.color.and_then(Paint::fixed),
        accent: theme.accent,
        quiet: theme.quiet,
        palette: theme.palette.clone(),
    }
}

/// A text style without what the theme's style says already, and without fonts that
/// name the theme part's: what is left is the placeholder's own.
fn minus(style: &PlaceholderStyle, theme: &Style) -> PlaceholderStyle {
    let chosen = |own: &Paint| *own != Paint::Theme(Role::Text) && Some(*own) != theme.color.map(Paint::Fixed);
    let level = |own: &LevelStyle| LevelStyle { color: own.color.filter(chosen), ..own.clone() };
    PlaceholderStyle {
        levels: style.levels.iter().map(level).collect(),
        size: style.size.filter(|size| Some(*size) != theme.size),
        color: style.color.filter(chosen),
        font: style.font.clone().filter(|font| !font.starts_with('+') && Some(font) != theme.font.as_ref()),
        ..style.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fonts_of_office_are_chosen_in_a_file_of_powerpoint_only() {
        let scheme = |name: &str, others: &str| {
            let text = format!(
                "<a:fontScheme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{name}\">\
                 <a:minorFont><a:latin typeface=\"Calibri\"/>{others}</a:minorFont></a:fontScheme>"
            );
            chooses_fonts(roxmltree::Document::parse(&text).unwrap().root_element())
        };
        assert!(scheme("Office", "<a:font script=\"Jpan\" typeface=\"Yu Gothic\"/>"));
        assert!(!scheme("Office", ""), "what decker writes for a theme without a font");
        assert!(scheme("Concourse", ""));
    }
}
