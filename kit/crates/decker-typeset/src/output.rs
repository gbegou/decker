//! What is made of compiled pages: pictures for the screen, PDF for the rest.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `typst_svg::svg`, `typst_render::render`,
//! `typst_pdf::{pdf, PdfOptions, PdfStandard}`, `typst::layout::PageRanges`.*

use std::borrow::Cow;
use std::num::NonZeroUsize;

use typst::foundations::Datetime;
use typst::layout::PageRanges;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use crate::engine::{Compiled, Origin};

/// Why a PDF could not be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PdfError {
    /// The layout asks for a PDF standard Typst does not know.
    #[error("`{0}` is not a supported PDF standard. Use a-2b, a-3b or ua-1, for example.")]
    UnknownStandard(String),
    /// The document does not meet the standard asked for, or Typst failed.
    #[error("Could not write the PDF: {0}")]
    Typst(String),
    /// The pages were typeset by parts, and a link leads out of them all: the document must be
    /// typeset whole first ([`ByParts::Never`](crate::ByParts::Never)).
    #[error("Could not write the PDF: a link leads nowhere.")]
    Unlinked,
}

/// A date and a time, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// The year.
    pub year: i32,
    /// The month, from 1.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
    /// The hour, from 0 to 23.
    pub hour: u8,
    /// The minute.
    pub minute: u8,
    /// The second.
    pub second: u8,
}

impl Moment {
    /// Now, by the clock of the computer.
    pub fn now() -> Option<Moment> {
        let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
        Moment::from_unix(i64::try_from(since_1970.as_secs()).ok()?)
    }

    /// The moment a number of seconds after the start of 1970.
    pub fn from_unix(seconds: i64) -> Option<Moment> {
        let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
        // The date of a count of days (Howard Hinnant's `civil_from_days`): the count is
        // moved to start on a 1st of March, so that the leap day ends a year.
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        // `try_from` turns a number into a smaller type, or fails if it does not fit.
        Some(Moment {
            year: i32::try_from(year).ok()?,
            month: u8::try_from(month).ok()?,
            day: u8::try_from(day).ok()?,
            hour: u8::try_from(rest / 3600).ok()?,
            minute: u8::try_from(rest % 3600 / 60).ok()?,
            second: u8::try_from(rest % 60).ok()?,
        })
    }
}

impl Compiled {
    /// A page as an SVG picture; `None` when there is no such page.
    pub fn svg(&self, page: usize) -> Option<String> {
        self.document.pages.get(page).map(typst_svg::svg)
    }

    /// A page painted in pixels, as a PNG picture, `pixels` pixels to a point; `None`
    /// when there is no such page or it cannot be painted. For a format that takes no
    /// vector picture (a Word file).
    pub fn png(&self, page: usize, pixels: f32) -> Option<Vec<u8>> {
        let page = self.document.pages.get(page)?;
        typst_render::render(page, pixels).encode_png().ok()
    }

    /// The document as a PDF.
    ///
    /// `standard` is the standard the PDF must meet (`a-2b`, `ua-1`…), empty for none;
    /// `created` is written in the file as the time it was made, which PDF/A wants.
    ///
    /// # Errors
    ///
    /// [`PdfError::UnknownStandard`] for a standard decker does not know;
    /// [`PdfError::Typst`] when the document does not meet the standard.
    pub fn pdf(&self, standard: &str, created: Option<Moment>) -> Result<Vec<u8>, PdfError> {
        self.pdf_with(standard, created, None)
    }

    /// The document as a PDF of some of its pages only: those whose numbers (from 0)
    /// are given, in the order of the document. As [`Compiled::pdf`] otherwise.
    ///
    /// # Errors
    ///
    /// As [`Compiled::pdf`].
    pub fn pdf_of_pages(&self, standard: &str, created: Option<Moment>, pages: &[usize]) -> Result<Vec<u8>, PdfError> {
        // Typst counts pages from 1, in ranges; each page kept is a range of its own.
        let ranges = pages.iter().filter_map(|page| NonZeroUsize::new(page + 1)).map(|one| Some(one)..=Some(one));
        self.pdf_with(standard, created, Some(PageRanges::new(ranges.collect())))
    }

    /// The document as a PDF, of the pages in `ranges` or of all of them.
    fn pdf_with(
        &self,
        standard: &str,
        created: Option<Moment>,
        ranges: Option<PageRanges>,
    ) -> Result<Vec<u8>, PdfError> {
        let timestamp = created
            .and_then(|at| Datetime::from_ymd_hms(at.year, at.month, at.day, at.hour, at.minute, at.second))
            .map(Timestamp::new_utc);
        let options =
            PdfOptions { standards: standards(standard)?, timestamp, page_ranges: ranges, ..PdfOptions::default() };
        let describe = |errors: &[typst::diag::SourceDiagnostic]| {
            errors.iter().map(|error| error.message.to_string()).collect::<Vec<_>>().join("; ")
        };
        let document = match &self.origin {
            Origin::Whole { .. } => Cow::Borrowed(&self.document),
            Origin::Parts(parts) => Cow::Owned(parts.linked().ok_or(PdfError::Unlinked)?),
        };
        match typst_pdf::pdf(&document, &options) {
            Ok(pdf) => Ok(pdf),
            // Typst can fail on the tags of an accessible PDF where the document itself
            // is sound. Unless an accessible PDF (PDF/UA) was asked for, the PDF is then
            // written without its tags.
            Err(errors) if !standard.contains("ua") && describe(&errors).contains("internal error") => {
                let untagged = PdfOptions { tagged: false, ..options };
                typst_pdf::pdf(&document, &untagged).map_err(|errors| PdfError::Typst(describe(&errors)))
            }
            Err(errors) => Err(PdfError::Typst(describe(&errors))),
        }
    }
}

/// The standards of Typst for a name such as `a-2b`.
fn standards(name: &str) -> Result<PdfStandards, PdfError> {
    let name = name.trim().to_ascii_lowercase();
    let standard = match name.as_str() {
        "" => return Ok(PdfStandards::default()),
        "a-1b" => PdfStandard::A_1b,
        "a-1a" => PdfStandard::A_1a,
        "a-2b" => PdfStandard::A_2b,
        "a-2u" => PdfStandard::A_2u,
        "a-2a" => PdfStandard::A_2a,
        "a-3b" => PdfStandard::A_3b,
        "a-3u" => PdfStandard::A_3u,
        "a-3a" => PdfStandard::A_3a,
        "a-4" => PdfStandard::A_4,
        "a-4f" => PdfStandard::A_4f,
        "a-4e" => PdfStandard::A_4e,
        "ua-1" => PdfStandard::Ua_1,
        _ => return Err(PdfError::UnknownStandard(name)),
    };
    PdfStandards::new(&[standard]).map_err(|error| PdfError::Typst(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Files};

    #[test]
    fn a_moment_is_the_date_of_a_count_of_seconds() {
        let moment = |year, month, day, hour, minute, second| Some(Moment { year, month, day, hour, minute, second });
        assert_eq!(Moment::from_unix(0), moment(1970, 1, 1, 0, 0, 0));
        assert_eq!(Moment::from_unix(951_782_400), moment(2000, 2, 29, 0, 0, 0));
        assert_eq!(Moment::from_unix(1_796_653_799), moment(2026, 12, 7, 14, 29, 59));
        assert_eq!(Moment::from_unix(-1), moment(1969, 12, 31, 23, 59, 59));
    }

    #[test]
    fn pages_become_pictures_and_pdf() {
        let compiled = Engine::new().compile("#set document(title: [T])\nHello", &Files::none()).unwrap();
        assert!(compiled.svg(0).unwrap().starts_with("<svg"));
        assert!(compiled.svg(1).is_none());
        assert!(compiled.pdf("", None).unwrap().starts_with(b"%PDF"));
        assert!(compiled.pdf_of_pages("", None, &[0]).unwrap().starts_with(b"%PDF"));
        assert!(compiled.pdf("a-2b", Moment::from_unix(0)).unwrap().starts_with(b"%PDF"));
        assert_eq!(compiled.pdf("b-52", None), Err(PdfError::UnknownStandard("b-52".into())));
    }
}
