//! Sends tickets on its own and fetches what became of them, for apps in the hands
//! of testers (see [`crate::Config::for_testers`]).
//!
//! Everything it has to remember is in a file next to the ticket, so a ticket that
//! was written offline still goes out after the app was closed and opened again.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{
    config::WebhookConfig,
    send::{Failure, Server},
    store::{self, Store},
    ticket::Ticket,
};

const FILE: &str = "delivery.toml";
/// How often to ask for answers.
const ASK_INTERVAL: Duration = Duration::from_secs(300);
/// The first pause after the server could not be reached. Doubles up to `ASK_INTERVAL`.
const RETRY: Duration = Duration::from_secs(30);
/// How long closing the app may take for a ticket that was just written.
const LAST_CHANCE: Duration = Duration::from_secs(3);

/// Where one ticket is on its way. Without this file, a ticket is never sent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Delivery {
    /// Lets the server recognise a ticket it already has, if its answer got lost.
    client_id: String,
    /// The only server and key it may be sent to, see [`WebhookConfig::recipient`].
    recipient: String,
    pub sent: bool,
    /// Why the last attempt failed.
    pub error: String,
    /// The number the team knows the ticket by.
    pub number: Option<u32>,
    /// Where to ask for the status, and the secret that proves whose ticket it is.
    status_url: Option<String>,
    receipt: Option<String>,
    /// There is an answer that was not looked at yet.
    pub unread: bool,
}

impl Delivery {
    pub fn read(dir: &Path) -> Option<Self> {
        toml::from_str(&fs::read_to_string(dir.join(FILE)).ok()?).ok()
    }

    fn write(&self, dir: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        store::replace(dir, FILE, &text)
    }

    /// Whether a ticket waits for somebody else: the directory was used with another
    /// server or key before.
    pub fn is_for_others(&self, recipient: &str) -> bool {
        !self.sent && self.recipient != recipient
    }
}

/// Hand a ticket over for sending. Its picture has to be in place by now.
pub(crate) fn enqueue(dir: &Path, recipient: String) -> Result<(), String> {
    use std::hash::{BuildHasher as _, RandomState};
    // Each one starts from fresh random keys, which is all an id needs.
    let random = || RandomState::new().hash_one(dir);
    Delivery {
        client_id: format!("{:016x}{:016x}", random(), random()),
        recipient,
        ..Default::default()
    }
    .write(dir)
}

pub(crate) fn mark_read(dir: &Path) -> Result<(), String> {
    match Delivery::read(dir) {
        Some(delivery) if delivery.unread => Delivery {
            unread: false,
            ..delivery
        }
        .write(dir),
        _ => Ok(()),
    }
}

/// The thread that does the work. Dropping it lets a ticket on its way finish.
pub(crate) struct Courier {
    wake: Option<Sender<()>>,
    closing: Arc<AtomicBool>,
    stopped: Receiver<()>,
}

impl Courier {
    /// `report` gets every message meant for the person in front of the app.
    pub fn start(
        store: Store,
        config: &WebhookConfig,
        report: impl Fn(Result<String, String>) + Send + 'static,
    ) -> Self {
        let (wake, woken) = channel();
        let (running, stopped) = channel();
        let closing = Arc::new(AtomicBool::new(false));
        let round = Round {
            store,
            server: Server::new(config),
            recipient: config.recipient(),
            closing: Arc::clone(&closing),
            report: Box::new(report),
        };
        std::thread::spawn(move || {
            let _running = running;
            round.repeat(&woken);
        });
        Self {
            wake: Some(wake),
            closing,
            stopped,
        }
    }

    /// Anything sent here makes the thread look for new tickets and answers.
    pub fn waker(&self) -> Option<Sender<()>> {
        self.wake.clone()
    }
}

impl Drop for Courier {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Relaxed);
        self.wake = None;
        let _ = self.stopped.recv_timeout(LAST_CHANCE);
    }
}

struct Round {
    store: Store,
    server: Server,
    recipient: String,
    closing: Arc<AtomicBool>,
    report: Box<dyn Fn(Result<String, String>) + Send>,
}

impl Round {
    fn repeat(&self, woken: &Receiver<()>) {
        let mut pause = RETRY;
        // Finished tickets rarely change, so they are only asked about once.
        let mut finished_too = true;
        loop {
            let wait = if self.run(finished_too) {
                finished_too = false;
                pause = RETRY;
                ASK_INTERVAL
            } else {
                let wait = pause;
                pause = (pause * 2).min(ASK_INTERVAL);
                wait
            };
            match woken.recv_timeout(wait) {
                Ok(()) => while woken.try_recv().is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Returns whether the server could be reached.
    fn run(&self, finished_too: bool) -> bool {
        if !self.store.dir().exists() {
            return true;
        }
        // Another running copy of the app looks after the same tickets.
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.store.dir().join(".lock"));
        if let Ok(lock) = &lock
            && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock))
        {
            return false;
        }
        let tickets: Vec<(PathBuf, Ticket, Delivery)> = self
            .store
            .load()
            .tickets
            .into_iter()
            .filter_map(|(dir, ticket)| {
                let delivery = Delivery::read(&dir)?;
                (!delivery.is_for_others(&self.recipient)).then_some((dir, ticket, delivery))
            })
            .collect();
        for (dir, ticket, delivery) in tickets.iter().filter(|(_, _, d)| !d.sent) {
            if !self.send(dir, ticket, delivery) {
                return false;
            }
        }
        for (dir, ticket, delivery) in tickets.iter().filter(|(_, _, d)| d.sent) {
            if self.closing.load(Ordering::Relaxed) {
                break;
            }
            if (finished_too || ticket.status.is_open()) && !self.ask(dir, ticket, delivery) {
                return false;
            }
        }
        true
    }

    fn send(&self, dir: &Path, ticket: &Ticket, delivery: &Delivery) -> bool {
        let id = ticket.id;
        let (failure, reachable) = match self.server.post(ticket, dir, Some(&delivery.client_id)) {
            Ok(answer) => {
                let sent = Delivery {
                    sent: true,
                    error: String::new(),
                    number: answer.number,
                    status_url: answer.status_url,
                    receipt: answer.receipt,
                    ..delivery.clone()
                };
                (self.report)(
                    sent.write(dir)
                        .and_then(|()| store::update(dir, |t| t.sent_to.push(answer.target)))
                        .map(|()| format!("Sent ticket #{id}")),
                );
                return true;
            }
            Err(Failure::Unreachable(e)) => (e, false),
            Err(Failure::Refused(e)) => (e, true),
        };
        if delivery.error != failure {
            let first = delivery.error.is_empty();
            let noted = Delivery {
                error: failure.clone(),
                ..delivery.clone()
            }
            .write(dir);
            if let Err(e) = noted {
                (self.report)(Err(e));
            } else if first && reachable {
                (self.report)(Err(format!(
                    "Ticket #{id} is saved, but not sent: {failure}"
                )));
            } else if first {
                (self.report)(Ok(format!(
                    "Ticket #{id} is saved and goes out once the server can be reached"
                )));
            }
        }
        reachable
    }

    fn ask(&self, dir: &Path, ticket: &Ticket, delivery: &Delivery) -> bool {
        let (Some(url), Some(receipt)) = (&delivery.status_url, &delivery.receipt) else {
            return true; // this server gives no answers
        };
        let state = match self.server.state(url, receipt) {
            Ok(state) => state,
            Err(failure) => return matches!(failure, Failure::Refused(_)),
        };
        if state.status == ticket.status && state.note == ticket.note {
            return true;
        }
        let answered = !state.note.is_empty() && state.note != ticket.note;
        let news = answered || (!state.status.is_open() && ticket.status.is_open());
        let mut message = format!("Ticket #{}: {}", ticket.id, state.status.label());
        if !state.note.is_empty() {
            message += &format!(". {}", state.note);
        }
        let mut saved = store::update(dir, |t| {
            t.status = state.status;
            t.note = state.note;
        });
        if news {
            saved = saved.and_then(|()| {
                Delivery {
                    unread: true,
                    ..delivery.clone()
                }
                .write(dir)
            });
        }
        match saved {
            Ok(()) if news => (self.report)(Ok(message)),
            Ok(()) => {}
            Err(e) => (self.report)(Err(e)),
        }
        true
    }
}
