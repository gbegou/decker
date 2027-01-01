//! Pictures of slides and pages for the small views of a window: the thumbnails, and the next
//! slide of a talk.
//!
//! A call that gives a picture can say how many pixels wide it is shown; the photos and plots
//! in the picture are then brought down to that size (see [`decker_typeset::small`], which says
//! why). It is done here, on the thread of the call, and not on the thread of the session: a
//! key typed in the presentation does not wait for it.

use decker_session::PageView;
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
            other => other,
        }
    }

    /// The page of a slide as the editor shows it, for its thumbnail `width` pixels wide.
    pub(crate) fn slides_thumbnail(&self, session: SessionId, slide: SlideId, width: u32) -> Reply {
        let question = Box::new(move |open: &mut decker_session::OpenPresentation| {
            Reply::SlidesPage(open.page_shown(slide).map(Box::new))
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
