//! The same measures on a long talk: typing in a text box, moving an element, going to another
//! slide, adding one, and what the windows of a talk that starts ask for.

use std::error::Error;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Instant;

use decker_session::{Event, SlideInput, SlideRequest, SlideSession};
use decker_slides::edit::{Command, Position, Selection};
use decker_slides::{Container, Point};
use decker_typeset::Engine;

use crate::{cpu, print, since, Timed, Took, PATIENCE, TIMES};

/// A presentation on its thread, and what it says.
struct Watched {
    /// The session.
    session: SlideSession,
    /// Its events, each with the moment it came.
    events: Receiver<(Instant, Event)>,
}

impl Watched {
    /// Sends something, and times the event that shows it: a slide drawn, or the selection.
    fn time(&self, request: SlideRequest, drawn: bool) -> Result<Took, Box<dyn Error>> {
        while self.events.try_recv().is_ok() {}
        let (start, worked) = (Instant::now(), cpu());
        self.session.send(request);
        let visible = loop {
            let (at, event) = self.events.recv_timeout(PATIENCE)?;
            let shows = match event {
                Event::SlideDelta(delta) => !drawn || !delta.pages.is_empty(),
                Event::SlideShown(_) => !drawn,
                _ => false,
            };
            if shows {
                break at.duration_since(start).as_secs_f64() * 1e3;
            }
        };
        self.session.settle();
        Ok(Took { visible, settled: since(start), cpu: cpu() - worked })
    }
}

/// Measures a talk of so many slides.
pub(crate) fn measure(slides: usize) -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    decker_corpus::talk::write_to(slides, folder.path())?;
    let engine = Arc::new(Engine::new());
    let (says, events) = channel();
    let start = Instant::now();
    let (session, _) = SlideSession::open(folder.path(), "speed", Arc::clone(&engine), move |event| {
        let _ = says.send((Instant::now(), event));
    })?;
    let watched = Watched { session, events };
    let (at, _) = watched.events.recv_timeout(PATIENCE)?;
    let first = at.duration_since(start).as_secs_f64() * 1e3;
    watched.session.settle();
    let all = since(start);
    let mut timed = editing(&watched, slides)?;
    timed.extend(presenting(&watched, &engine)?);
    print(&format!("{:<11}{slides:>6}{first:>8.0}{all:>8.0}", "talk"), &timed);
    Ok(())
}

/// Does what a person who prepares a talk does.
fn editing(watched: &Watched, slides: usize) -> Result<Vec<Timed>, Box<dyn Error>> {
    let mut done: Vec<Timed> = Vec::new();
    for (name, rank) in [("start", 1), ("middle", slides / 2), ("end", slides - 1)] {
        let text =
            watched.session.ask(move |open| open.presentation().slides()[rank].elements[1].id).ok_or("closed")?;
        watched.session.send(SlideRequest::Select(Selection::caret(Position::paragraph(text, 0, 4))));
        let typed = "depths of".chars().take(TIMES);
        let typed = typed.map(|letter| watched.time(SlideRequest::Input(SlideInput::Type(letter.to_string())), true));
        done.push((name, typed.collect::<Result<_, _>>()?));
    }
    let (slide, text) = watched
        .session
        .ask(move |open| {
            let slide = &open.presentation().slides()[slides / 2];
            (slide.id, slide.elements[1].id)
        })
        .ok_or("closed")?;
    let on = |slide| Container::Slide(slide);
    watched.session.send(SlideRequest::Select(Selection::elements(on(slide), vec![text])));
    let nudge = |_| watched.time(SlideRequest::Run(Command::Nudge(Point { x: 1.0, y: 0.0 })), true);
    done.push(("move", (0..TIMES).map(nudge).collect::<Result<_, _>>()?));
    let all = watched.session.ask(|open| open.presentation().slides().iter().map(|one| one.id).collect::<Vec<_>>());
    let all = all.ok_or("closed")?;
    let go = |at: usize| watched.time(SlideRequest::Select(Selection::on(on(all[at * 9 % all.len()]))), false);
    done.push(("go", (0..TIMES).map(go).collect::<Result<_, _>>()?));
    watched.session.send(SlideRequest::Select(Selection::on(on(all[all.len() / 2]))));
    let layout = || Some("Title and content".to_string());
    let add = |_| watched.time(SlideRequest::Run(Command::AddSlide { layout: layout() }), true);
    done.push(("add slide", (0..TIMES).map(add).collect::<Result<_, _>>()?));
    Ok(done)
}

/// Does what the windows of a talk ask when it starts, and at the next slides.
fn presenting(watched: &Watched, engine: &Arc<Engine>) -> Result<Vec<Timed>, Box<dyn Error>> {
    let ask = |rank: usize| -> Result<Took, Box<dyn Error>> {
        let (engine, start, worked) = (Arc::clone(engine), Instant::now(), cpu());
        watched.session.ask(move |open| {
            let slide = open.presentation().slides()[rank].id;
            open.layers(&engine, slide).map(|_| ())
        });
        let took = since(start);
        Ok(Took { visible: took, settled: took, cpu: cpu() - worked })
    };
    let first = vec![ask(0)?];
    Ok(vec![("start talk", first), ("next slide", (1..=TIMES).map(ask).collect::<Result<_, _>>()?)])
}
