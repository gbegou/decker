//! What is made of compiled pages: pictures for the screen, PDF for the rest.
//!
//! *Written for Typst 0.14. What to check at an upgrade: `typst_svg::svg`, `typst_render::render`,
//! `typst_pdf::{pdf, PdfOptions, PdfStandard}`, `typst::layout::PageRanges`.*

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::panic::{catch_unwind, AssertUnwindSafe};

use decker_doc::{FileDate, WrittenMetadata};
use typst::foundations::{Datetime, Smart};
use typst::layout::{PageRanges, PagedDocument};
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use crate::engine::{Compiled, Origin};
use crate::symbol_links::SymbolLinks;
use crate::{pictures_clean, spoken};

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
    /// PDF/UA was asked for a document without a title.
    #[error("Could not write the PDF: PDF/UA needs a title. Give the document one, or choose another standard.")]
    NoTitle,
    /// PDF/UA was asked for an anonymous file, which has no title.
    #[error(
        "Could not write the PDF: PDF/UA needs a title in the metadata, and an anonymous file has none. \
         Choose another standard, or keep the metadata."
    )]
    AnonymousTitle,
    /// PDF/A was asked for a file without a date.
    #[error("Could not write the PDF: PDF/A needs a date. Set one, or choose another standard.")]
    NoDate,
    /// A PDF without tags was asked for in a standard for accessible files.
    #[error("Could not write the PDF: this standard needs accessibility tags. Keep them, or choose another standard.")]
    NoTags,
    /// Some of the pages were asked for in a standard for accessible files.
    #[error(
        "Could not write the PDF: this standard needs accessibility tags, which only a PDF of all the pages can have. \
         Export all the pages, or choose another standard."
    )]
    PartNeedsTags,
}

/// What a PDF is to be: [`Compiled::pdf_as`] writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfRequest<'a> {
    /// The standard the PDF must meet (`a-2b`, `ua-1`…); empty for none.
    pub standard: &'a str,
    /// Whether the PDF says what each piece of it is (a heading, a list, a figure), for screen
    /// readers and for copying text. The file is smaller without. A file of some of the pages has
    /// none whatever is asked: Typst 0.14 stops short on a piece whose start is on a page left
    /// out, and its own command line leaves the tags out for the same reason.
    pub tagged: bool,
    /// The numbers, from 0, of the pages to write; `None` for all of them.
    pub pages: Option<&'a [usize]>,
    /// The metadata; `None` for what the source says of itself (`set document(…)`), which is
    /// right for a Typst project written by hand.
    pub metadata: Option<&'a WrittenMetadata>,
    /// The time of the export, written when the metadata wants it.
    pub now: Option<Moment>,
    /// The links from the symbols to the list of symbols; `None` for none.
    pub symbols: Option<&'a SymbolLinks>,
}

impl Default for PdfRequest<'_> {
    fn default() -> Self {
        PdfRequest { standard: "", tagged: true, pages: None, metadata: None, now: None, symbols: None }
    }
}

/// The date of an anonymous PDF/A, midnight on 1 January 2000. PDF/A demands a date, and the
/// true one could tell who made the file from when; this one is the same for everybody, and
/// too old to be believed.
const NEUTRAL_DATE: Moment = Moment { year: 2000, month: 1, day: 1, hour: 0, minute: 0, second: 0 };

/// A date and a time, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// The year, as the calendar counts them: 2026.
    pub year: i32,
    /// The month, from 1.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
    /// The hour, from 0 to 23.
    pub hour: u8,
    /// The minute, from 0 to 59.
    pub minute: u8,
    /// The second, from 0 to 59.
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
        self.document.pages.get(page).map(|page| typst_svg::svg(&crate::svg_letters::page_with_shapes(page)))
    }

    /// A page painted in pixels, as a PNG picture, `pixels` pixels to a point; `None`
    /// when there is no such page or it cannot be painted. For a format that takes no
    /// vector picture (a Word file).
    pub fn png(&self, page: usize, pixels: f32) -> Option<Vec<u8>> {
        let page = self.document.pages.get(page)?;
        typst_render::render(page, pixels).encode_png().ok()
    }

    /// Whether each row of pixels of a page, white or see-through, has something dark on it, two rows to a point: for the tests that
    /// look at the space between things.
    #[cfg(test)]
    pub(crate) fn inked_rows(&self, page: usize) -> Vec<bool> {
        let picture = typst_render::render(&self.document.pages[page], 2.0);
        let rows = picture.pixels().chunks(picture.width() as usize);
        rows.map(|row| row.iter().any(|pixel| pixel.alpha() - pixel.red() > 55)).collect()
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
        self.pdf_as(&PdfRequest { standard, now: created, ..PdfRequest::default() })
    }

    /// The document as the PDF asked for.
    ///
    /// # Errors
    ///
    /// As [`Compiled::pdf`], and [`PdfError::NoTitle`], [`PdfError::AnonymousTitle`] and
    /// [`PdfError::NoDate`] when the standard demands metadata that the request leaves out.
    pub fn pdf_as(&self, asked: &PdfRequest) -> Result<Vec<u8>, PdfError> {
        let standards = standards(asked.standard)?;
        let name = asked.standard.trim().to_ascii_lowercase();
        // PDF/UA, and the levels of PDF/A whose name ends with an a, are about the tags.
        if name.starts_with("ua") || (name.starts_with("a-") && name.ends_with('a')) {
            if asked.pages.is_some() {
                return Err(PdfError::PartNeedsTags);
            } else if !asked.tagged {
                return Err(PdfError::NoTags);
            }
        }
        let mut document = match &self.origin {
            Origin::Whole { .. } => Cow::Borrowed(&self.document),
            Origin::Parts(parts) => Cow::Owned(parts.linked().ok_or(PdfError::Unlinked)?),
        };
        let mut now = asked.now;
        if let Some(metadata) = asked.metadata {
            now = allowed(metadata, &name, now)?;
            // The pages are shared, not copied.
            describe_as(document.to_mut(), metadata);
        }
        let tagged = asked.tagged && asked.pages.is_none();
        // The words of the formulas are read through the tags: without them they go nowhere.
        if tagged {
            spoken::describe(document.to_mut());
        }
        // Typst counts pages from 1, in ranges; each page kept is a range of its own.
        let one = |page: &usize| NonZeroUsize::new(page + 1).map(|one| Some(one)..=Some(one));
        let options = PdfOptions {
            standards,
            tagged,
            timestamp: now.and_then(datetime).map(Timestamp::new_utc),
            page_ranges: asked.pages.map(|pages| PageRanges::new(pages.iter().filter_map(one).collect())),
            // The id of the file, when it has no title and no author, comes from the pages alone.
            ident: Smart::Auto,
        };
        let mut pdf = match asked.symbols {
            Some(symbols) => {
                let mut linked = document.as_ref().clone();
                symbols.put_on(&mut linked);
                // PDF/UA refuses a link in what a table repeats at the top of a page: the file is then without.
                written(&linked, &options, asked.standard).or_else(|_| written(&document, &options, asked.standard))?
            }
            None => written(&document, &options, asked.standard)?,
        };
        if asked.metadata.is_some_and(|metadata| metadata.anonymous) {
            pictures_clean::clean(&mut pdf);
        }
        Ok(pdf)
    }
}

/// Has Typst write the PDF.
fn written(document: &PagedDocument, options: &PdfOptions, standard: &str) -> Result<Vec<u8>, PdfError> {
    let describe = |errors: &[typst::diag::SourceDiagnostic]| {
        errors.iter().map(|error| error.message.to_string()).collect::<Vec<_>>().join("; ")
    };
    // Typst stops short where a standard refuses a picture that is inside another.
    let whole = catch_unwind(AssertUnwindSafe(|| typst_pdf::pdf(document, options)));
    let Ok(whole) = whole else {
        return Err(PdfError::Typst(String::from("this standard does not allow one of the pictures")));
    };
    match whole {
        Ok(pdf) => Ok(pdf),
        // Typst can fail on the tags of an accessible PDF where the document itself
        // is sound. Unless an accessible PDF (PDF/UA) was asked for, the PDF is then
        // written without its tags.
        Err(errors) if !standard.contains("ua") && describe(&errors).contains("internal error") => {
            let untagged = PdfOptions {
                tagged: false,
                standards: options.standards.clone(),
                page_ranges: options.page_ranges.clone(),
                ..*options
            };
            typst_pdf::pdf(document, &untagged).map_err(|errors| PdfError::Typst(describe(&errors)))
        }
        Err(errors) => Err(PdfError::Typst(describe(&errors))),
    }
}

/// Checks that a standard allows the metadata asked for, and gives the time to write in the
/// file when the metadata has no date of its own.
fn allowed(metadata: &WrittenMetadata, standard: &str, now: Option<Moment>) -> Result<Option<Moment>, PdfError> {
    let (archive, accessible) = (standard.starts_with("a-"), standard.starts_with("ua"));
    if accessible && metadata.title.is_empty() {
        return Err(if metadata.anonymous { PdfError::AnonymousTitle } else { PdfError::NoTitle });
    }
    match metadata.date {
        _ if metadata.anonymous => Ok(archive.then_some(NEUTRAL_DATE)),
        FileDate::None if archive => Err(PdfError::NoDate),
        FileDate::None => Ok(None),
        FileDate::Automatic | FileDate::On { .. } => Ok(now),
    }
}

/// Makes a document say this metadata of itself, whatever its source says.
fn describe_as(document: &mut PagedDocument, metadata: &WrittenMetadata) {
    let words = |text: &str| (!text.is_empty()).then(|| text.into());
    let info = &mut document.info;
    info.title = words(&metadata.title);
    info.description = words(&metadata.subject);
    info.author = metadata.authors.iter().map(|name| name.as_str().into()).collect();
    info.keywords = metadata.keywords.iter().map(|word| word.as_str().into()).collect();
    info.date = match metadata.date {
        FileDate::On { year, month, day } => Smart::Custom(Datetime::from_ymd(i32::from(year), month, day)),
        // The time given with the options, if any.
        FileDate::Automatic | FileDate::None => Smart::Auto,
    };
}

/// A moment as Typst has it; `None` when there is no such day.
fn datetime(at: Moment) -> Option<Datetime> {
    Datetime::from_ymd_hms(at.year, at.month, at.day, at.hour, at.minute, at.second)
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
        assert!(compiled
            .pdf_as(&PdfRequest { pages: Some(&[0]), ..PdfRequest::default() })
            .unwrap()
            .starts_with(b"%PDF"));
        assert!(compiled.pdf("a-2b", Moment::from_unix(0)).unwrap().starts_with(b"%PDF"));
        assert_eq!(compiled.pdf("b-52", None), Err(PdfError::UnknownStandard("b-52".into())));
    }
}
