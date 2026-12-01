//! Fil de relais entre le canal du cœur et la destination de l'interface.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::coalesce::Coalescer;
use super::event::ProgressEvent;
use super::failure::ended_without_terminal;
use super::model::TaskKind;
use super::sink::{ProgressSink, SinkClosed};

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) struct RelayConfig {
    pub kind: TaskKind,
    pub receiver: Receiver<ProgressEvent>,
    pub sink: Box<dyn ProgressSink>,
    pub interval: Duration,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(super) fn run(config: RelayConfig) {
    let mut relay = Relay::new(config);
    while relay.pump() {}
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
struct Relay {
    kind: TaskKind,
    receiver: Receiver<ProgressEvent>,
    coalescer: Coalescer,
    sink: Box<dyn ProgressSink>,
    saw_terminal: bool,
    failure_logged: bool,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
impl Relay {
    fn new(config: RelayConfig) -> Self {
        Self {
            kind: config.kind,
            receiver: config.receiver,
            coalescer: Coalescer::new(config.interval),
            sink: config.sink,
            saw_terminal: false,
            failure_logged: false,
        }
    }

    /// `true` tant que le flux n'est pas terminé.
    fn pump(&mut self) -> bool {
        let incoming = pull(&self.receiver, self.coalescer.remaining(Instant::now()));
        match incoming {
            Incoming::Event(event) => self.on_event(event),
            Incoming::Timeout => {
                let due = self.coalescer.take_due(Instant::now());
                self.deliver(due);
                true
            }
            Incoming::Closed => self.on_closed(),
        }
    }

    fn on_event(&mut self, event: ProgressEvent) -> bool {
        let stop = event.is_terminal();
        let batch = self.coalescer.accept(Instant::now(), event);
        self.deliver(batch);
        if stop {
            self.saw_terminal = true;
        }
        !stop
    }

    fn on_closed(&mut self) -> bool {
        if self.saw_terminal {
            return false;
        }
        tracing::error!(
            code = "tasks.ended_without_terminal",
            kind = self.kind.as_code()
        );
        let synthetic = ProgressEvent::Failed {
            error: ended_without_terminal(self.kind),
        };
        self.on_event(synthetic)
    }

    fn deliver(&mut self, batch: Vec<ProgressEvent>) {
        for event in batch {
            if let Err(SinkClosed) = self.sink.send_event(event) {
                self.note_failure();
            }
        }
    }

    fn note_failure(&mut self) {
        if self.failure_logged {
            return;
        }
        tracing::warn!(code = "tasks.progress_undelivered");
        self.failure_logged = true;
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
enum Incoming {
    Event(ProgressEvent),
    Timeout,
    Closed,
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn pull(receiver: &Receiver<ProgressEvent>, wait: Option<Duration>) -> Incoming {
    match wait {
        None => read_blocking(receiver),
        Some(delay) => read_timeout(receiver, delay),
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn read_blocking(receiver: &Receiver<ProgressEvent>) -> Incoming {
    match receiver.recv() {
        Ok(event) => Incoming::Event(event),
        Err(_disconnected) => Incoming::Closed,
    }
}

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
fn read_timeout(receiver: &Receiver<ProgressEvent>, delay: Duration) -> Incoming {
    match receiver.recv_timeout(delay) {
        Ok(event) => Incoming::Event(event),
        Err(RecvTimeoutError::Timeout) => Incoming::Timeout,
        Err(RecvTimeoutError::Disconnected) => Incoming::Closed,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::error::ErrorCode;
    use crate::tasks::registry_tests::{locked, memory};

    #[test]
    fn closed_channel_without_terminal_flushes_pending_step_and_sends_failed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (sink, captured) = memory(false);
        tx.send(ProgressEvent::Started).expect("started");
        tx.send(ProgressEvent::Step {
            done: 1,
            total: Some(2),
            step: "progress.test.one".to_owned(),
        })
        .expect("step 1");
        tx.send(ProgressEvent::Step {
            done: 2,
            total: Some(2),
            step: "progress.test.two".to_owned(),
        })
        .expect("step 2");
        drop(tx);
        run(RelayConfig {
            kind: TaskKind::Cleanup,
            receiver: rx,
            sink,
            interval: Duration::from_hours(1),
        });
        let seen = locked(&captured.events).clone();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0], ProgressEvent::Started);
        assert_eq!(
            seen[1],
            ProgressEvent::Step {
                done: 2,
                total: Some(2),
                step: "progress.test.two".to_owned(),
            }
        );
        assert!(matches!(
            &seen[2],
            ProgressEvent::Failed { error }
                if error.code == ErrorCode::TasksEndedWithoutTerminal
                    && error.params.get("kind").map(String::as_str) == Some("cleanup")
        ));
    }
}
