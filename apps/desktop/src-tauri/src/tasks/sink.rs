//! Destination des messages de progression. Les tests en fournissent une sans Tauri.

use super::event::ProgressEvent;

/// Échec d'envoi : la fenêtre est fermée, ou le destinataire a lâché le canal.
#[derive(Debug)]
pub(crate) struct SinkClosed;

/// Extrémité d'envoi du relais. Une implémentation par le `Channel` de Tauri vit à part.
pub(crate) trait ProgressSink: Send {
    /// # Errors
    ///
    /// `SinkClosed` si le destinataire n'accepte plus de message.
    fn send_event(&mut self, event: ProgressEvent) -> Result<(), SinkClosed>;
}
