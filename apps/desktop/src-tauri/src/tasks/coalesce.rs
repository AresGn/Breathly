//! Coalescence des `step` : le dernier, au plus un par intervalle (ADR 0015).
//!
//! `started` et le message terminal passent toujours. Le terminal est précédé du dernier
//! `step` retenu, sans réordonner. La valeur de départ de l'intervalle n'est pas mesurée.

use std::time::{Duration, Instant};

use super::event::{EventRole, ProgressEvent};

/// Valeur de départ, non vérifiée en conditions réelles (ADR 0015).
pub(crate) const PROGRESS_COALESCE_INTERVAL: Duration = Duration::from_millis(50);

pub(super) struct Coalescer {
    pending: Option<ProgressEvent>,
    last_emit: Option<Instant>,
    hold_started: Option<Instant>,
    interval: Duration,
}

impl Coalescer {
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            pending: None,
            last_emit: None,
            hold_started: None,
            interval,
        }
    }

    /// Délai avant qu'un `step` retenu soit dû. `None` s'il n'y a rien à émettre.
    #[must_use]
    pub(super) fn remaining(&self, now: Instant) -> Option<Duration> {
        let deadline = self.deadline()?;
        if now >= deadline {
            Some(Duration::ZERO)
        } else {
            Some(deadline.saturating_duration_since(now))
        }
    }

    #[must_use]
    pub(super) fn accept(&mut self, now: Instant, event: ProgressEvent) -> Vec<ProgressEvent> {
        match event.role() {
            EventRole::Step => self.push_step(now, event),
            EventRole::Signal | EventRole::Terminal => self.push_passthrough(now, event),
        }
    }

    /// Émet le `step` retenu si sa fenêtre est ouverte.
    #[must_use]
    pub(super) fn take_due(&mut self, now: Instant) -> Vec<ProgressEvent> {
        if self.remaining(now) != Some(Duration::ZERO) {
            return Vec::new();
        }
        self.take_pending(now).into_iter().collect()
    }

    fn push_step(&mut self, now: Instant, event: ProgressEvent) -> Vec<ProgressEvent> {
        if self.pending.is_none() {
            self.hold_started = Some(now);
        }
        self.pending = Some(event);
        self.take_due(now)
    }

    fn push_passthrough(&mut self, now: Instant, event: ProgressEvent) -> Vec<ProgressEvent> {
        let mut batch = Vec::new();
        if let Some(step) = self.take_pending(now) {
            batch.push(step);
        }
        batch.push(event);
        batch
    }

    fn take_pending(&mut self, now: Instant) -> Option<ProgressEvent> {
        let step = self.pending.take()?;
        self.last_emit = Some(now);
        self.hold_started = None;
        Some(step)
    }

    fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref()?;
        let start = self.last_emit.or(self.hold_started)?;
        start.checked_add(self.interval)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(done: u64) -> ProgressEvent {
        ProgressEvent::Step {
            done,
            total: Some(10),
            step: "progress.test.item".to_owned(),
        }
    }

    fn at(base: Instant, millis: u64) -> Instant {
        base + Duration::from_millis(millis)
    }

    #[test]
    fn burst_keeps_only_the_last_step_then_the_terminal() {
        let base = Instant::now();
        let mut coalescer = Coalescer::new(PROGRESS_COALESCE_INTERVAL);
        let mut sent = Vec::new();
        sent.extend(coalescer.accept(base, ProgressEvent::Started));
        for done in 1..=5 {
            sent.extend(coalescer.accept(base, step(done)));
        }
        sent.extend(coalescer.accept(base, ProgressEvent::Finished));
        assert_eq!(
            sent,
            vec![ProgressEvent::Started, step(5), ProgressEvent::Finished]
        );
    }

    #[test]
    fn a_step_is_emitted_once_per_interval_and_order_is_kept() {
        let base = Instant::now();
        let mut coalescer = Coalescer::new(Duration::from_millis(50));
        assert!(coalescer.accept(base, step(1)).is_empty());
        assert!(coalescer.accept(at(base, 10), step(2)).is_empty());
        assert_eq!(coalescer.take_due(at(base, 49)), Vec::new());
        assert_eq!(coalescer.take_due(at(base, 50)), vec![step(2)]);
        assert!(coalescer.accept(at(base, 60), step(3)).is_empty());
        assert_eq!(coalescer.take_due(at(base, 100)), vec![step(3)]);
    }

    #[test]
    fn zero_interval_forwards_every_step_in_order() {
        let base = Instant::now();
        let mut coalescer = Coalescer::new(Duration::ZERO);
        let mut sent = vec![];
        sent.extend(coalescer.accept(base, ProgressEvent::Started));
        for done in 1..=3 {
            sent.extend(coalescer.accept(at(base, done), step(done)));
        }
        sent.extend(coalescer.accept(at(base, 4), ProgressEvent::Cancelled));
        assert_eq!(
            sent,
            vec![
                ProgressEvent::Started,
                step(1),
                step(2),
                step(3),
                ProgressEvent::Cancelled,
            ]
        );
    }

    #[test]
    fn default_interval_is_fifty_milliseconds() {
        assert_eq!(PROGRESS_COALESCE_INTERVAL, Duration::from_millis(50));
    }
}
