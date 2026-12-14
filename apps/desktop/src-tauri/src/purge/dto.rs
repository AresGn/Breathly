//! Réponses des commandes de vidage. Aucun chemin : un identifiant, le nom du fichier, des tailles (SEC3).

use serde::Serialize;

/// Un élément de la liste consultable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct PurgeListItem {
    /// Identifiant opaque émis par l'aperçu.
    pub id: String,
    /// Nom du fichier, sans son dossier.
    pub name: String,
    /// Taille en octets, absente si elle n'a pas pu être mesurée.
    pub size_bytes: Option<u64>,
}

/// Aperçu : nombre, taille, liste et jeton lié à cette liste (US-037.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct PurgePreviewDto {
    /// Nombre d'éléments listés.
    pub count: u64,
    /// Somme des tailles listées, en octets.
    pub size_bytes: u64,
    /// Liste consultable.
    pub items: Vec<PurgeListItem>,
    /// Jeton à usage unique, lié à `items`.
    pub token: String,
}

/// Espace réellement libéré par le vidage (ADR 0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, export_to = "./"))]
pub(crate) struct PurgeResultDto {
    /// Somme des tailles détruites, en octets.
    pub freed_bytes: u64,
    /// Nombre d'éléments détruits.
    pub count: u64,
}
