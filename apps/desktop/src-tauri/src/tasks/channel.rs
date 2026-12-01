//! Adaptateur `Channel` de Tauri. Seul fichier du registre qui nomme Tauri (ADR 0015).

use tauri::ipc::Channel;

use super::event::ProgressEvent;
use super::sink::{ProgressSink, SinkClosed};

#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) struct ChannelSink {
    channel: Channel<ProgressEvent>,
}

impl ProgressSink for ChannelSink {
    fn send_event(&mut self, event: ProgressEvent) -> Result<(), SinkClosed> {
        self.channel.send(event).map_err(|_| SinkClosed)
    }
}

/// Emballe le canal reçu par une commande de lancement. Détruit avec le relais, après le terminal.
#[must_use]
#[allow(
    dead_code,
    reason = "start est branché par les commandes de lancement (#61, #86, #113)"
)]
pub(crate) fn sink_for_channel(channel: Channel<ProgressEvent>) -> ChannelSink {
    ChannelSink { channel }
}
