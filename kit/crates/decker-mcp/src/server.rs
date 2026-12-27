//! The server: it reads requests from the program that runs the assistant, and answers them.
//!
//! Two threads:
//!
//! - the **reader** reads a line at a time. What needs no document (what the server is, which
//!   tools it has) it answers at once; a call of a tool it hands to the worker; that a call is
//!   no longer wanted it notes;
//! - the **worker** runs the calls one after the other, in the order they came: an assistant
//!   that sends an edit and then a picture means the picture after the edit.
//!
//! The server ends when its input does, which is how a program stops it. Documents are then
//! closed; what was not saved stays as a recovery copy, offered at the next opening.

use std::collections::{BTreeSet, HashMap};
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use decker_host::Host;
use decker_session::Settings;
use serde_json::{json, Value};

use crate::access;
use crate::consent::{Caller, Permission, Question};
use crate::desk::Desk;
use crate::link::reach::{self, Reach};
use crate::outcome::{Outcome, Stop};
use crate::prompts;
use crate::protocol::{self, Form, Program, Said};
use crate::rpc::{self, Failure, Message, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND};
use crate::tools::{self, Tool};

/// The longest line taken: a document's worth of text, many times over.
const LONGEST: u64 = 32 * 1024 * 1024;

/// How long the answer to a question may take to come back with its ticket.
const TICKET: Duration = Duration::from_secs(15 * 60);

/// How often a worker that waits for an answer looks whether the call is still wanted.
const LOOK: Duration = Duration::from_millis(200);

/// How a person started the server.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Setup {
    /// The folders it may touch.
    pub roots: Vec<PathBuf>,
    /// What it may do without asking.
    pub allowed: BTreeSet<Permission>,
    /// Whether every edit is only proposed.
    pub propose: bool,
}

/// Locks a mutex, taking it even when a thread that panicked left it: the data is still good.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A call of a tool.
struct Job {
    /// The id of the request.
    id: Value,
    /// Who asks.
    program: Program,
    /// Its parameters.
    params: Value,
}

/// What the two threads share.
struct Shared<W: Write> {
    /// Where the answers go, one line at a time.
    output: Mutex<W>,
    /// The ids of the calls that wait for an answer. One that is no longer wanted is taken
    /// out, and gets none.
    wanted: Mutex<Vec<Value>>,
}

impl<W: Write> Shared<W> {
    /// Writes a message. A program that no longer listens is about to close the input too.
    fn write(&self, message: &Value) {
        let mut output = locked(&self.output);
        let _ = writeln!(output, "{message}").and_then(|()| output.flush());
    }

    /// Whether a call still waits for its answer.
    fn is_wanted(&self, id: &Value) -> bool {
        locked(&self.wanted).contains(id)
    }

    /// Takes a call out of those that wait. Whether it was there.
    fn settle(&self, id: &Value) -> bool {
        let mut wanted = locked(&self.wanted);
        let at = wanted.iter().position(|one| one == id);
        at.map(|at| wanted.swap_remove(at)).is_some()
    }
}

/// Serves until the input ends.
///
/// # Errors
///
/// What the operating system says when the input cannot be read.
pub fn serve<W: Write + Send + 'static>(input: impl BufRead, output: W, host: Host, setup: Setup) -> io::Result<()> {
    let shared = Arc::new(Shared { output: Mutex::new(output), wanted: Mutex::default() });
    let tools = Arc::new(tools::all());
    let (jobs, waiting) = mpsc::channel();
    let (answers, answered) = mpsc::channel();
    let settings = host.library_settings();
    let worker = Worker {
        desk: Desk::alone(host),
        setup,
        tools: Arc::clone(&tools),
        shared: Arc::clone(&shared),
        answered,
        granted: BTreeSet::new(),
        tickets: HashMap::new(),
        asked: 0,
        reach: Reach::default(),
    };
    let worker = thread::spawn(move || worker.work(&waiting));
    let reader = Reader { tools, shared, jobs, answers, shaken: None, settings };
    let read = reader.read(input);
    // The reader is gone and with it the way to the worker, which ends after its last call.
    let _ = worker.join();
    read
}

/// The thread that reads.
struct Reader<W: Write> {
    /// What a program can call: listed for it, and looked up when it calls one.
    tools: Arc<Vec<Tool>>,
    /// See [`Shared`].
    shared: Arc<Shared<W>>,
    /// The way to the worker.
    jobs: Sender<Job>,
    /// The way back for what the person said, with the id of the question.
    answers: Sender<(Value, Option<Value>)>,
    /// The program that shook hands, if one did.
    shaken: Option<Program>,
    /// Where the person's library is named, for the prompts.
    settings: Settings,
}

impl<W: Write> Reader<W> {
    /// Reads lines until there are no more.
    fn read(mut self, mut input: impl BufRead) -> io::Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            if (&mut input).take(LONGEST).read_until(b'\n', &mut line)? == 0 {
                // Nobody waits for the calls that are left.
                locked(&self.shared.wanted).clear();
                return Ok(());
            }
            if line.len() as u64 == LONGEST && line.last() != Some(&b'\n') {
                skip_line(&mut input)?;
                let failure = Failure::new(INVALID_REQUEST, "The line is too long.");
                self.shared.write(&rpc::failure(None, &failure));
            } else if !line.trim_ascii().is_empty() {
                self.take(&line);
            }
        }
    }

    /// Takes one line.
    fn take(&mut self, line: &[u8]) {
        match rpc::read(line) {
            Err((id, failure)) => self.shared.write(&rpc::failure(id.as_ref(), &failure)),
            Ok(Message::Notification { method, params }) => {
                if method == "notifications/cancelled" {
                    self.shared.settle(&params["requestId"]);
                }
            }
            Ok(Message::Response { id, result }) => {
                let _ = self.answers.send((id, result));
            }
            Ok(Message::Request { id, method, params }) => match self.request(&id, &method, params) {
                Ok(Some(result)) => self.shared.write(&rpc::answer(&id, &result)),
                Ok(None) => {}
                Err(failure) => self.shared.write(&rpc::failure(Some(&id), &failure)),
            },
        }
    }

    /// Answers a request; `None` when the answer comes later.
    fn request(&mut self, id: &Value, method: &str, params: Value) -> Result<Option<Value>, Failure> {
        if method == "initialize" {
            let (program, answer) = protocol::shake(&params)?;
            self.shaken = Some(program);
            return Ok(Some(answer));
        }
        let alone = protocol::program_of(&params)?;
        if method == "ping" && alone.is_none() {
            return Ok(Some(json!({})));
        }
        let Some(program) = alone.or_else(|| self.shaken.clone()) else {
            return Err(Failure::new(
                INVALID_PARAMS,
                "The request does not say which revision of the protocol it speaks, and there was no `initialize`.",
            ));
        };
        match (method, program.form) {
            ("server/discover", Form::Alone) => Ok(Some(protocol::discovered())),
            ("tools/list", form) => Ok(Some(protocol::listed(form, &self.tools))),
            ("prompts/list", form) => Ok(Some(protocol::kept(form, prompts::listed()))),
            ("prompts/get", form) => {
                prompts::got(&params, &self.settings).map(|got| Some(protocol::in_form(form, got)))
            }
            ("tools/call", _) => {
                self.check_call(&params)?;
                locked(&self.shared.wanted).push(id.clone());
                // The worker is there for as long as this thread reads.
                let _ = self.jobs.send(Job { id: id.clone(), program, params });
                Ok(None)
            }
            ("subscriptions/listen", Form::Alone) => {
                // It stays open and nothing is ever said on it.
                self.shared.write(&protocol::subscribed(id));
                Ok(None)
            }
            _ => Err(Failure::new(METHOD_NOT_FOUND, format!("There is no method `{method}` here."))),
        }
    }

    /// Refuses a call of a tool that is not there.
    fn check_call(&self, params: &Value) -> Result<(), Failure> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err(Failure::new(INVALID_PARAMS, "The call does not name a tool."));
        };
        if !self.tools.iter().any(|tool| tool.name == name) {
            return Err(Failure::new(INVALID_PARAMS, format!("There is no tool `{name}`.")));
        }
        if params.get("arguments").is_some_and(|arguments| !arguments.is_object()) {
            return Err(Failure::new(INVALID_PARAMS, "The arguments must be a JSON object."));
        }
        Ok(())
    }
}

/// Reads past the end of a line without keeping it.
fn skip_line(input: &mut impl BufRead) -> io::Result<()> {
    loop {
        let held = input.fill_buf()?;
        if held.is_empty() {
            return Ok(());
        }
        let end = held.iter().position(|byte| *byte == b'\n');
        let used = end.map_or(held.len(), |end| end + 1);
        input.consume(used);
        if end.is_some() {
            return Ok(());
        }
    }
}

/// A call that waits for the person, in the form of the protocol without a handshake: the
/// program calls again, with the answer and the ticket.
struct Ticket {
    /// The tool that was called.
    name: String,
    /// With which arguments: the answer is for these only.
    arguments: Value,
    /// What the person allowed in the rounds before.
    granted: BTreeSet<String>,
    /// What they are asked now.
    question: Question,
    /// When.
    since: Instant,
}

/// The thread that runs the tools.
struct Worker<W: Write> {
    /// The open documents.
    desk: Desk,
    /// How the server was started.
    setup: Setup,
    /// What a program can call: the worker runs them.
    tools: Arc<Vec<Tool>>,
    /// See [`Shared`].
    shared: Arc<Shared<W>>,
    /// What the person said, for a program that shook hands.
    answered: Receiver<(Value, Option<Value>)>,
    /// What the person allowed for as long as the server runs.
    granted: BTreeSet<String>,
    /// The calls that wait for the person, by a word only the program they were given to
    /// knows.
    tickets: HashMap<String, Ticket>,
    /// How many questions were asked, for the ids of the next.
    asked: u64,
    /// The apps that are running.
    reach: Reach,
}

/// What became of a call that another program could run.
enum Elsewhere {
    /// It ran there.
    Ran(Outcome),
    /// It was given up meanwhile.
    GivenUp,
    /// No app has the document open: it runs here.
    Nowhere,
}

/// What a question led to.
enum Next {
    /// The person allowed it: the tool runs again.
    GoOn,
    /// The call ends with this answer.
    Answer(Value),
    /// The call is no longer wanted.
    Drop,
}

impl<W: Write + Send + 'static> Worker<W> {
    /// Runs the calls as they come, then closes the documents.
    fn work(mut self, waiting: &Receiver<Job>) {
        for job in waiting {
            // A call may be given up before its turn.
            if !self.shared.is_wanted(&job.id) {
                continue;
            }
            let (shared, id) = (Arc::clone(&self.shared), job.id.clone());
            self.desk.work_while(move || shared.is_wanted(&id));
            let started = std::time::Instant::now();
            let result = self.run(&job);
            let name = job.params["name"].as_str().unwrap_or_default();
            log::debug!("tool {name} answered in {:.1} ms", started.elapsed().as_secs_f64() * 1e3);
            if self.shared.settle(&job.id) {
                if let Some(result) = result {
                    self.shared.write(&rpc::answer(&job.id, &result));
                }
            }
        }
        self.desk.close_all();
    }

    /// Runs a call, asking the person what has to be asked. `None` when it was given up.
    fn run(&mut self, job: &Job) -> Option<Value> {
        let form = job.program.form;
        let name = job.params["name"].as_str().unwrap_or_default();
        let tool = self.tools.iter().find(|tool| tool.name == name)?.clone();
        let arguments = job.params.get("arguments").cloned().unwrap_or_else(|| json!({}));
        let mut caller = Caller {
            name: job.program.name.clone(),
            roots: self.setup.roots.clone(),
            allowed: self.setup.allowed.clone(),
            granted: self.granted.clone(),
            propose: self.setup.propose,
        };
        match self.in_a_window(job, name, &arguments, &caller) {
            Elsewhere::Ran(outcome) => return Some(protocol::called(form, &outcome)),
            Elsewhere::GivenUp => return None,
            Elsewhere::Nowhere => {}
        }
        if let Err(outcome) = self.redeem(job, name, &arguments, &mut caller) {
            return Some(protocol::called(form, &outcome));
        }
        loop {
            let outcome = match tool.run(&self.desk, &caller, arguments.clone()) {
                Ok(outcome) => outcome,
                Err(Stop::Refused(why)) => Outcome::refusal(why),
                Err(Stop::Ask(question)) => match self.ask(job, name, &arguments, &mut caller, question) {
                    Next::GoOn => continue,
                    Next::Answer(answer) => return Some(answer),
                    Next::Drop => return None,
                },
            };
            return Some(protocol::called(form, &outcome));
        }
    }

    /// Runs a call in the app that has its document open in a window, if one has. The person
    /// answers there what has to be asked.
    fn in_a_window(&mut self, job: &Job, name: &str, arguments: &Value, caller: &Caller) -> Elsewhere {
        let wanted = || self.shared.is_wanted(&job.id);
        if name == "list_documents" {
            return self.listed_everywhere(job, name, arguments, caller);
        }
        let Some(document) = arguments["document"].as_str() else { return Elsewhere::Nowhere };
        // A path that makes no sense is refused by the tool, with its words.
        let Ok(path) = access::resolve(caller, document) else { return Elsewhere::Nowhere };
        // What this server changed and did not save would be lost by going to the window.
        if self.desk.holds_unsaved(&path) {
            return Elsewhere::Nowhere;
        }
        let Some(app) = self.reach.holding(&path) else { return Elsewhere::Nowhere };
        self.desk.let_go(&path);
        match reach::run(&app, name, arguments, caller, wanted) {
            Some(outcome) => Elsewhere::Ran(outcome),
            None => Elsewhere::GivenUp,
        }
    }

    /// The list of documents: what the apps have open, then what this server has and could
    /// open.
    fn listed_everywhere(&mut self, job: &Job, name: &str, arguments: &Value, caller: &Caller) -> Elsewhere {
        let mut texts = Vec::new();
        for app in self.reach.apps() {
            match reach::run(&app, name, arguments, caller, || self.shared.is_wanted(&job.id)) {
                Some(outcome) if !outcome.refused && !outcome.text.is_empty() => texts.push(outcome.text),
                Some(_) => {}
                None => return Elsewhere::GivenUp,
            }
        }
        let tool = self.tools.iter().find(|tool| tool.name == name);
        let own = tool.map(|tool| tool.run(&self.desk, caller, arguments.clone()));
        match own {
            Some(Ok(outcome)) if !texts.is_empty() => {
                texts.push(outcome.text);
                Elsewhere::Ran(Outcome::text(texts.join("\n")))
            }
            _ => Elsewhere::Nowhere,
        }
    }

    /// Asks the person, in the way the program has.
    fn ask(&mut self, job: &Job, name: &str, arguments: &Value, caller: &mut Caller, question: Question) -> Next {
        let form = job.program.form;
        if !job.program.asks {
            return Next::Answer(protocol::called(form, &Outcome::refusal(question.unanswerable())));
        }
        if form == Form::Alone {
            self.tickets.retain(|_, ticket| ticket.since.elapsed() < TICKET);
            let word = decker_host::random_word();
            let answer = protocol::input_required(&question, &word);
            let granted = caller.granted.difference(&self.granted).cloned().collect();
            let (name, arguments) = (name.to_string(), arguments.clone());
            self.tickets.insert(word, Ticket { name, arguments, granted, question, since: Instant::now() });
            return Next::Answer(answer);
        }
        self.asked += 1;
        let id = json!(format!("decker-{}", self.asked));
        let request = json!({
            "jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": protocol::asked(&question),
        });
        self.shared.write(&request);
        let answer = loop {
            match self.answered.recv_timeout(LOOK) {
                Ok((answered, result)) if answered == id => break result,
                // The answer to a question of a call given up since.
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if self.shared.is_wanted(&job.id) => {}
                Err(_) => return Next::Drop,
            }
        };
        if self.settled(caller, &question, protocol::said(answer.as_ref())) {
            Next::GoOn
        } else {
            Next::Answer(protocol::called(form, &Outcome::refusal(question.declined())))
        }
    }

    /// Notes what the person said to a question. Whether it was a yes.
    fn settled(&mut self, caller: &mut Caller, question: &Question, said: Said) -> bool {
        if said == Said::No {
            return false;
        }
        if said == Said::WhileRunning {
            self.granted.insert(question.subject.clone());
        }
        caller.granted.insert(question.subject.clone());
        true
    }

    /// Takes the ticket a call comes back with, and what the person said. A ticket is good
    /// once, for a while, and for the very call it was given to: the answer to one question
    /// cannot be used for another.
    fn redeem(&mut self, job: &Job, name: &str, arguments: &Value, caller: &mut Caller) -> Result<(), Outcome> {
        let Some(word) = job.params.get("requestState") else { return Ok(()) };
        let ticket = word.as_str().and_then(|word| self.tickets.remove(word));
        let good =
            |ticket: &Ticket| ticket.since.elapsed() < TICKET && ticket.name == name && ticket.arguments == *arguments;
        let Some(ticket) = ticket.filter(good) else {
            return Err(Outcome::refusal(
                "This answer comes too late or belongs to another call: call the tool again.",
            ));
        };
        caller.granted.extend(ticket.granted);
        let answer = &job.params["inputResponses"]["permission"];
        if self.settled(caller, &ticket.question, protocol::said(Some(answer))) {
            Ok(())
        } else {
            Err(Outcome::refusal(ticket.question.declined()))
        }
    }
}
