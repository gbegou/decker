//! Pictures of slides and pages as large as the views of a window show them: the canvas, the
//! slide of a talk, the thumbnails.
//!
//! A call that gives a picture can say how many pixels wide it is shown; the photos and plots
//! in the picture are then brought down to that size (see [`decker_typeset::small`], which says
//! why). It is done here, on the thread of the call, and not on the thread of the session: a
//! key typed in the presentation does not wait for it.

use decker_session::{OpenPresentation, PageView};
use decker_slides::SlideId;

use crate::host::Host;
use crate::messages::{Reply, SessionId};

impl Host {
    /// A reply that holds a page, for a view `width` pixels wide; as it is without a width.
    pub(crate) fn for_width(&self, reply: Reply, width: Option<u32>) -> Reply {
        let Some(width) = width else { return reply };
        match reply {
            Reply::SlidesPage(Some(mut shown)) => {
                self.shrink(&mut shown.page, width);
                Reply::SlidesPage(Some(shown))
            }
            Reply::PdfPage(Some(mut page)) => {
                self.shrink(&mut page, width);
                Reply::PdfPage(Some(page))
            }
            Reply::LayoutPage(Some(mut page)) => {
                self.shrink(&mut page, width);
                Reply::LayoutPage(Some(page))
            }
            Reply::LayoutPictures(mut pictures) => {
                self.shrink_all(pictures.iter_mut().map(|picture| &mut picture.page), width);
                Reply::LayoutPictures(pictures)
            }
            Reply::SlidesOverview(mut overview) => {
                self.shrink_all(overview.slides.iter_mut().map(|slide| &mut slide.page), width);
                Reply::SlidesOverview(overview)
            }
            Reply::SlidesCompared(mut compared) => {
                // `flatten` leaves out the side a slide added or removed does not have.
                let sides = compared.changes.iter_mut().flat_map(|change| [&mut change.before, &mut change.after]);
                self.shrink_all(sides.flatten().map(|slide| &mut slide.page), width);
                Reply::SlidesCompared(compared)
            }
            other => other,
        }
    }

    /// Makes the pictures of several pages small; one that could not be typeset is `None`.
    fn shrink_all<'a>(&self, pages: impl Iterator<Item = &'a mut Option<PageView>>, width: u32) {
        for page in pages.flatten() {
            self.shrink(page, width);
        }
    }

    /// The page of a slide as the editor shows it, or of the layout being edited, for a view
    /// `width` pixels wide.
    pub(crate) fn slides_fitted(&self, session: SessionId, slide: Option<SlideId>, width: u32) -> Reply {
        let engine = std::sync::Arc::clone(&self.engine);
        let question = Box::new(move |open: &mut OpenPresentation| match slide {
            Some(slide) => Reply::SlidesPage(open.page_shown(slide).map(Box::new)),
            None => Reply::LayoutPage(open.design_page(&engine).map(Box::new)),
        });
        self.for_width(self.ask_slides(session, question), Some(width))
    }

    /// The layers of a slide with builds, for a view where the whole slide is `width` pixels
    /// wide; as they are without a width.
    pub(crate) fn slides_layers(&self, session: SessionId, slide: SlideId, width: Option<u32>) -> Reply {
        let engine = std::sync::Arc::clone(&self.engine);
        // What the slide measures comes with its layers, which may be smaller than it is.
        let asked = self.ask_slides_later(session, move |open| {
            (open.layers(&engine, slide), open.presentation().settings.size.width)
        });
        let (layers, points) = match asked.and_then(|answered| answered.recv().ok()) {
            Some((Ok(layers), points)) => (layers, points),
            Some((Err(why), _)) => return Reply::Failed(why),
            None => return crate::slides::unknown(session),
        };
        let small = |mut layers: decker_session::SlideLayers| {
            if let Some(width) = width {
                for picture in layers.layers.iter_mut().flat_map(|layer| &mut layer.pictures) {
                    self.shrink_svg(&mut picture.svg, width, points);
                }
            }
            Box::new(layers)
        };
        Reply::SlidesLayers(layers.map(small))
    }

    /// Makes the pictures of a page small, for a view `width` pixels wide.
    fn shrink(&self, page: &mut PageView, width: u32) {
        self.shrink_svg(&mut page.svg, width, page.width);
    }

    /// Makes the pictures of an SVG small, for a view `width` pixels wide of something `points`
    /// points wide.
    fn shrink_svg(&self, svg: &mut String, width: u32, points: f64) {
        // `take` leaves an empty text in the place of the SVG, which is then given back changed.
        let whole = std::mem::take(svg);
        *svg = self.small.shrunk(whole, f64::from(width) / points.max(1.0));
    }
}

#[cfg(test)]
mod tests {
    use base64::prelude::{Engine as _, BASE64_STANDARD};
    use decker_session::{
        ComparedSlide, LayoutPicture, OverviewSlide, SlideDifference, SlidePage, SlidesCompared, SlidesOverview,
    };

    use super::*;

    /// A page with a picture of 256 by 256 pixels, shown at a tenth of its width.
    fn page() -> PageView {
        let png = BASE64_STANDARD.encode(include_bytes!("../../decker/icons/library/128x128@2x.png"));
        let image = format!(r#"<image href="data:image/png;base64,{png}" width="96" height="96"/>"#);
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{image}</svg>"#);
        PageView { index: 0, width: 960.0, height: 540.0, label: None, svg }
    }

    /// Every reply that holds pages, each with one or two.
    fn replies() -> Vec<Reply> {
        let slide = || Some(ComparedSlide { rank: 0, title: String::new(), page: Some(page()) });
        let moved = SlideDifference { before: slide(), after: slide(), changed: true, notes: false, moved: false };
        let added = SlideDifference { before: None, ..moved.clone() };
        let overview = OverviewSlide { title: String::new(), section: None, page: Some(page()) };
        vec![
            Reply::SlidesPage(Some(Box::new(SlidePage { slide: SlideId(1), page: page() }))),
            Reply::PdfPage(Some(Box::new(page()))),
            Reply::LayoutPage(Some(Box::new(page()))),
            Reply::LayoutPictures(vec![LayoutPicture { name: "Plot".to_string(), page: Some(page()) }]),
            Reply::SlidesOverview(Box::new(SlidesOverview {
                title: String::new(),
                slides: vec![overview],
                layouts: vec![],
            })),
            Reply::SlidesCompared(Box::new(SlidesCompared { changes: vec![moved, added], design: false })),
        ]
    }

    #[test]
    fn every_page_asked_for_a_width_has_its_pictures_made_for_it() {
        let host = Host::new(|_| {});
        let whole = page().svg;
        for reply in replies() {
            let letters = |reply: &Reply| serde_json::to_string(reply).unwrap();
            let asked = letters(&host.for_width(reply.clone(), Some(200)));
            // The start of the picture is in each page it is in, whole.
            let picture = &whole[whole.find("base64,").unwrap()..][..400];
            assert!(letters(&reply).contains(picture), "{reply:?}");
            assert!(!asked.contains(picture) && asked.contains("base64,"), "left whole: {asked}");
            assert_eq!(letters(&host.for_width(reply.clone(), None)), letters(&reply), "without a width, as it is");
        }
    }
}
