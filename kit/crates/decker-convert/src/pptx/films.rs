//! Videos: an MP4 goes in the file and plays, as PowerPoint's own do.
//!
//! A video is a picture (its still) that names a film twice: `a:videoFile`, as every version reads, and
//! `p14:media`, which says the film is in the file. When it plays is in the timing tree of the slide
//! (`builds.rs`). PowerPoint plays neither WebM nor a file that is not there: the still takes its place,
//! unless the same video is beside it as an MP4 (`tide.mp4` beside `tide.webm`), which is then the one added.
//! decker converts no video itself: that takes an encoder as large as decker.

use decker_slides::{Element, PictureBox, Play, Video};

use super::elements::Placed;
use super::markup::{geometry, Orientation};
use super::{Part, Writer};
use crate::docx::pictures::Media;

/// A picture of one gray point, for a video without a still: PowerPoint wants one.
pub(crate) const GRAY: [u8; 67] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0, 58, 126, 155,
    85, 0, 0, 0, 10, 73, 68, 65, 84, 120, 218, 99, 8, 0, 0, 0, 82, 0, 81, 90, 169, 163, 58, 0, 0, 0, 0, 73, 69, 78, 68,
    174, 66, 96, 130,
];

/// The name of that picture among the pictures of the file: no file of a folder has it.
const GRAY_NAME: &str = "/gray";

/// A film on a slide, for its timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Film {
    /// Its shape.
    pub shape: u32,
    /// The click it starts at by itself (0 with the slide); `None` when the presenter clicks on it.
    pub from: Option<u32>,
    /// Whether it starts again at its end.
    pub looping: bool,
    /// Whether its sound is heard.
    pub sound: bool,
}

/// The click an element is first shown at.
fn shown_at(element: &Element) -> u32 {
    (0..=element.last_step()).find(|click| element.appearance_at(*click).opacity > 0.0).unwrap_or(0)
}

impl Writer<'_> {
    /// A video. An animated GIF is a picture, which PowerPoint plays.
    pub(super) fn video(&mut self, part: &mut Part, placed: &Placed<'_>, video: &Video) -> String {
        let as_picture = |source: &str| PictureBox {
            picture: decker_doc::Picture { source: source.to_string(), ..decker_doc::Picture::default() },
            // It covers its box: a plate would only hide what shows through it.
            plate: Some(false),
            ..PictureBox::default()
        };
        if video.source.to_lowercase().ends_with(".gif") {
            return self.picture(part, placed, &as_picture(&video.source));
        }
        match self.film_of(&video.source) {
            Ok(name) => self.film(part, placed, video, &name),
            Err(why) => {
                let message = format!(
                    "The video {} was not added to the PowerPoint file, and its poster frame takes its place: {why}.",
                    video.source
                );
                self.warn(&part.place.clone(), "pptx.video", &message);
                match &video.poster {
                    Some(poster) => self.picture(part, placed, &as_picture(poster)),
                    None => self.stand_in(part, placed, &format!("[{}]", video.source)),
                }
            }
        }
    }

    /// The shape of a film that is in the file under `name`.
    fn film(&mut self, part: &mut Part, placed: &Placed<'_>, video: &Video, name: &str) -> String {
        let still = video.poster.as_ref().and_then(|poster| match self.media_of(poster) {
            Ok(stored) => Some(stored.name),
            Err(why) => {
                let message = format!("Could not add the picture {poster} to the PowerPoint file: {why}.");
                self.warn(&part.place.clone(), "pptx.picture", &message);
                None
            }
        });
        let still = still.unwrap_or_else(|| self.gray());
        let target = format!("../media/{name}");
        let (linked, embedded) = (part.relations.id("video", &target), part.relations.id("media", &target));
        let picture = part.relations.id("image", &format!("../media/{still}"));
        part.films.push(Film {
            shape: placed.id,
            from: (video.play == Play::WhenShown).then(|| shown_at(placed.element)),
            looping: video.looping,
            sound: video.sound,
        });
        // The action that makes a click on it play it.
        let identity = placed.identity("");
        let identity = identity.trim_end_matches("/>");
        format!(
            "<p:pic><p:nvPicPr>{identity}><a:hlinkClick r:id=\"\" action=\"ppaction://media\"/></p:cNvPr>\
             <p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr><a:videoFile r:link=\"{linked}\"/>\
             <p:extLst><p:ext uri=\"{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}\"><p14:media r:embed=\"{embedded}\"/>\
             </p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed=\"{picture}\"/><a:stretch>\
             <a:fillRect/></a:stretch></p:blipFill><p:spPr>{}{}</p:spPr></p:pic>",
            placed.frame("a:xfrm", Orientation::default()),
            geometry("rect")
        )
    }

    /// The name in `ppt/media/` of a film, put there the first time; or why it is not.
    fn film_of(&mut self, source: &str) -> Result<String, String> {
        let (stem, extension) = source.rsplit_once('.').unwrap_or((source, ""));
        let mut extension = extension.to_lowercase();
        let twin = format!("{stem}.mp4");
        let mut source = source;
        if !matches!(extension.as_str(), "mp4" | "m4v") {
            if self.read_beside(&twin).is_err() {
                return Err(format!(
                    "PowerPoint does not play .{extension} videos. Convert it to MP4 with another program (HandBrake, \
                     VLC, ffmpeg), then insert the MP4 in its place or save it beside it as {twin}"
                ));
            }
            (source, extension) = (&twin, String::from("mp4"));
        }
        if let Some(media) = self.media.iter().find(|media| media.source == source) {
            return Ok(media.name.clone());
        }
        let bytes = self.read_beside(source)?;
        let bytes = self.cleaner.file(source, bytes);
        let name = format!("media{}.{extension}", self.next_media());
        self.media.push(Media { source: source.to_string(), name: name.clone(), bytes, svg: None });
        Ok(name)
    }

    /// The name of the gray picture of videos without a still, put in the file the first time.
    fn gray(&mut self) -> String {
        if let Some(media) = self.media.iter().find(|media| media.source == GRAY_NAME) {
            return media.name.clone();
        }
        let name = format!("image{}.png", self.next_media());
        self.media.push(Media { source: GRAY_NAME.to_string(), name: name.clone(), bytes: GRAY.to_vec(), svg: None });
        name
    }
}
