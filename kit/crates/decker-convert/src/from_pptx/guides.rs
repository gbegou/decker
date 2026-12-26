//! The guides of shapes: the numbers Office computes the outline of a shape with, and the part of it its text is in.
//!
//! A guide has a name and a formula of one operation (`*/ w adj1 100000`, `+- r 0 x1`) on numbers, on other guides and
//! on the measures of the shape (`w`, `hc`, `ss`…). Angles are in 60 000ths of a degree.

use std::collections::HashMap;

use decker_slides::Rect;
use roxmltree::Node;

use super::pen::fraction;
use super::xml::{child, children, A};

/// Where the text of each ready-made shape is (see its first lines).
const AREAS: &str = include_str!("text_areas.txt");

/// The guides of a shape, in the units of its width and height.
#[derive(Debug, Clone)]
pub(super) struct Guides<'a> {
    /// The width of the shape.
    width: f64,
    /// Its height.
    height: f64,
    /// Those computed so far.
    known: HashMap<&'a str, f64>,
}

/// How many units a degree is.
const DEGREE: f64 = 60_000.0;

impl<'a> Guides<'a> {
    /// The guides of a shape that has none of its own yet.
    pub fn new((width, height): (f64, f64)) -> Guides<'a> {
        Guides { width: width.max(1.0), height: height.max(1.0), known: HashMap::new() }
    }

    /// The guides a shape's own geometry (`a:custGeom`) lists.
    pub fn of_custom(custom: Node<'a, '_>, size: (f64, f64)) -> Guides<'a> {
        let mut guides = Guides::new(size);
        for list in ["avLst", "gdLst"] {
            guides.listed(child(custom, A, list));
        }
        guides
    }

    /// Computes the guides of a list (`a:avLst`, `a:gdLst`).
    fn listed(&mut self, list: Option<Node<'a, '_>>) {
        for guide in list.into_iter().flat_map(|list| children(list, A, "gd")) {
            if let (Some(name), Some(formula)) = (guide.attribute("name"), guide.attribute("fmla")) {
                self.compute(name, formula);
            }
        }
    }

    /// Computes a guide.
    fn compute(&mut self, name: &'a str, formula: &str) {
        let mut words = formula.split_whitespace();
        let operation = words.next().unwrap_or_default();
        let mut next = || words.next().map_or(0.0, |word| self.value(word));
        let (x, y, z) = (next(), next(), next());
        let share = |value: f64, by: f64| if by == 0.0 { 0.0 } else { value / by };
        let angle = |units: f64| (units / DEGREE).to_radians();
        let value = match operation {
            "val" => x,
            "*/" => share(x * y, z),
            "+-" => x + y - z,
            "+/" => share(x + y, z),
            "?:" if x > 0.0 => y,
            "?:" => z,
            "abs" => x.abs(),
            "sqrt" => x.max(0.0).sqrt(),
            "min" => x.min(y),
            "max" => x.max(y),
            "pin" => y.max(x).min(z),
            "mod" => (x * x + y * y + z * z).sqrt(),
            "sin" => x * angle(y).sin(),
            "cos" => x * angle(y).cos(),
            "tan" => x * angle(y).tan(),
            "at2" => y.atan2(x).to_degrees() * DEGREE,
            "cat2" => x * z.atan2(y).cos(),
            "sat2" => x * z.atan2(y).sin(),
            _ => 0.0,
        };
        self.known.insert(name, value);
    }

    /// What a word of a formula, or of a place, is: a number, a guide, or a measure of the shape; 0 for any other.
    pub fn value(&self, word: &str) -> f64 {
        if let Some(known) = self.known.get(word) {
            return *known;
        }
        let (w, h) = (self.width, self.height);
        // A part of a measure: `wd2` is half of the width.
        let part = |measure: &str, whole: f64| {
            word.strip_prefix(measure).and_then(|by| by.parse::<f64>().ok()).filter(|by| *by > 0.0).map(|by| whole / by)
        };
        match word {
            "l" | "t" => 0.0,
            "w" | "r" => w,
            "h" | "b" => h,
            "hc" => w / 2.0,
            "vc" => h / 2.0,
            "ss" => w.min(h),
            "ls" => w.max(h),
            "cd2" => 180.0 * DEGREE,
            "cd4" => 90.0 * DEGREE,
            "cd8" => 45.0 * DEGREE,
            "3cd4" => 270.0 * DEGREE,
            "3cd8" => 135.0 * DEGREE,
            "5cd8" => 225.0 * DEGREE,
            "7cd8" => 315.0 * DEGREE,
            _ => {
                let number = word.parse().ok().filter(|number: &f64| number.is_finite());
                let part = || part("wd", w).or_else(|| part("hd", h)).or_else(|| part("ssd", w.min(h)));
                number.or_else(part).unwrap_or(0.0)
            }
        }
    }

    /// The part of the shape between four guides, in shares of it; `None` for all of it, or for none.
    fn area(&self, [left, top, right, bottom]: [&str; 4]) -> Option<Rect> {
        let (left, right) = (self.value(left) / self.width, self.value(right) / self.width);
        let (top, bottom) = (self.value(top) / self.height, self.value(bottom) / self.height);
        let area = Rect::new(fraction(left), fraction(top), fraction(right - left), fraction(bottom - top));
        (area.width > 0.0 && area.height > 0.0 && area != Rect::new(0.0, 0.0, 1.0, 1.0)).then_some(area)
    }
}

/// The part of a shape of a size its text is in, in shares of it; `None` for all of it. `properties` are those of the
/// shape (`p:spPr`).
pub(super) fn text_area(properties: Node<'_, '_>, size: (f64, f64)) -> Option<Rect> {
    if let Some(custom) = child(properties, A, "custGeom") {
        let rect = child(custom, A, "rect")?;
        let [left, top, right, bottom] = ["l", "t", "r", "b"].map(|side| rect.attribute(side));
        return Guides::of_custom(custom, size).area([left?, top?, right?, bottom?]);
    }
    let preset = child(properties, A, "prstGeom")?;
    let name = preset.attribute("prst")?;
    let line = AREAS.lines().find(|line| line.split(" | ").next() == Some(name))?;
    let mut parts = line.split(" | ").skip(1);
    let mut sides = parts.next()?.split(' ');
    let sides = [sides.next()?, sides.next()?, sides.next()?, sides.next()?];
    let own = child(preset, A, "avLst");
    let mut guides = Guides::new(size);
    guides.listed(own);
    for (guide, formula) in parts.filter_map(|part| part.split_once('=')) {
        // What the file says of a shape goes before what it is usually.
        if !(formula.starts_with("val ") && guides.known.contains_key(guide)) {
            guides.compute(guide, formula);
        }
    }
    guides.area(sides)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The side of the square in a circle, as a share of its width.
    pub const ROOT: f64 = 70_711.0 / 100_000.0;

    /// The part of a shape of 200 by 100 its text is in, from its geometry.
    fn area(geometry: &str) -> Option<[f64; 4]> {
        let text = format!("<spPr xmlns:a=\"{A}\">{geometry}</spPr>");
        let tree = roxmltree::Document::parse(&text).expect("well formed");
        let area = text_area(tree.root_element(), (200.0, 100.0))?;
        Some([area.x, area.y, area.width, area.height])
    }

    #[test]
    fn the_text_of_a_ready_made_shape_is_in_a_part_of_it() {
        let ready =
            |name: &str, own: &str| area(&format!("<a:prstGeom prst=\"{name}\"><a:avLst>{own}</a:avLst></a:prstGeom>"));
        assert_eq!(ready("rect", ""), None);
        assert_eq!(ready("triangle", ""), Some([0.25, 0.5, 0.5, 0.5]));
        assert_eq!(ready("triangle", "<a:gd name=\"adj\" fmla=\"val 0\"/>"), Some([0.0, 0.5, 0.5, 0.5]));
        assert_eq!(ready("rightArrow", ""), Some([0.0, 0.25, 0.875, 0.5]));
        assert_eq!(ready("ellipse", ""), Some([0.14645, 0.14645, ROOT, ROOT]));
        assert_eq!(ready("pie", ""), ready("ellipse", ""));
        // An upright star of five points, as other programs compute it.
        assert_eq!(ready("star5", ""), Some([0.30902, 0.38197, 0.38196, 0.38196]));
    }

    #[test]
    fn a_shape_of_its_own_says_where_its_text_is_by_its_guides() {
        let own = |rect: &str| {
            area(&format!(
                "<a:custGeom><a:avLst/><a:gdLst><a:gd name=\"half\" fmla=\"*/ w 1 2\"/>\
                 <a:gd name=\"low\" fmla=\"+- b 0 20\"/></a:gdLst>{rect}<a:pathLst/></a:custGeom>"
            ))
        };
        assert_eq!(own("<a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/>"), None);
        assert_eq!(own("<a:rect l=\"half\" t=\"10\" r=\"r\" b=\"low\"/>"), Some([0.5, 0.1, 0.5, 0.7]));
        assert_eq!(own(""), None);
    }
}
