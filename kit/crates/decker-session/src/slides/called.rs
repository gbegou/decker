//! What a presentation is called, while its first slide says it.
//!
//! A new presentation is called as its file, and so does its title slide. The person types the title
//! on the slide, sees it there, and finds the name of the file at the foot of each slide and in the
//! PDF: the title of the presentation is a field of a panel they never opened. So as long as the two
//! are the same, what is typed in the one is the other. A title given in the panel is left alone from
//! then on, as it is another one.

use decker_slides::{ElementKind, Operation, Presentation, Transaction};
use decker_text::Text;

/// The title typed on the first slide, its lines as one. `None` when it has no box for one.
fn on_first_slide(presentation: &Presentation) -> Option<Text> {
    let slide = presentation.slides().first()?;
    let title = slide.elements.iter().find(|element| match &element.kind {
        ElementKind::Text(text_box) => text_box.placeholder.as_deref() == Some("title"),
        _ => false,
    })?;
    let mut whole = Text::default();
    for part in title.kind.parts() {
        let Some(line) = title.kind.text(&part).filter(|line| !line.is_empty()) else { continue };
        if !whole.is_empty() {
            whole.append(Text::plain(" "));
        }
        whole.append(line.clone());
    }
    Some(whole)
}

/// Whether the presentation is called as its first slide says.
pub(super) fn as_first_slide(presentation: &Presentation) -> bool {
    on_first_slide(presentation).is_some_and(|title| title.to_plain() == presentation.meta.title.to_plain())
}

/// Calls the presentation as its first slide says, and gives what undoes it. `None` when there is
/// nothing to do.
pub(super) fn follow_first_slide(presentation: &mut Presentation) -> Option<Transaction> {
    let title = on_first_slide(presentation)?;
    if title == presentation.meta.title {
        return None;
    }
    let mut meta = presentation.meta.clone();
    meta.title = title;
    let operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
    presentation.apply_all(Transaction { name: "Typing".to_string(), operations }).ok()
}
