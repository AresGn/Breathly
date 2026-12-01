/** Seul module autorisé à importer `@tauri-apps/*` (CODING.md §1). */
export { invoke } from '@tauri-apps/api/core';
/** Erreur du contrat : types générés depuis Rust (ADR 0016), jamais un `as`. */
export type { AppError } from '#lib/generated/AppError.js';
export type { ErrorCode } from '#lib/generated/ErrorCode.js';
export type { ErrorKey } from '#lib/generated/ErrorKey.js';
