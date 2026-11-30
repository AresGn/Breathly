/** Seul module autorisé à importer `@tauri-apps/*` (CODING.md §1). */
export { invoke } from '@tauri-apps/api/core';
/** Erreur du contrat : type généré depuis Rust (ADR 0016), jamais un `as`. */
export type { AppError } from '#lib/generated/AppError.js';
