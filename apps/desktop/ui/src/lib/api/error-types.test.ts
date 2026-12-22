import { describe, expect, it } from 'vitest';
import type { AppError, ErrorCode, ErrorKey } from './tauri.js';

const KEY_FOR_CODE = {
	'desktop.not_implemented': 'errors.desktop.not_implemented',
	'tasks.already_running': 'errors.tasks.already_running',
	'tasks.unknown_id': 'errors.tasks.unknown_id',
	'tasks.not_running': 'errors.tasks.not_running',
	'tasks.still_running': 'errors.tasks.still_running',
	'tasks.panicked': 'errors.tasks.panicked',
	'tasks.spawn_failed': 'errors.tasks.spawn_failed',
	'tasks.id_exhausted': 'errors.tasks.id_exhausted',
	'tasks.ended_without_terminal': 'errors.tasks.ended_without_terminal',
	'clean.token_invalid': 'errors.clean.token_invalid', // secret-scan: allow — code d'erreur, pas un secret
	'clean.token_expired': 'errors.clean.token_expired', // secret-scan: allow — code d'erreur, pas un secret
	'clean.token_used': 'errors.clean.token_used', // secret-scan: allow — code d'erreur, pas un secret
	'clean.empty_selection': 'errors.clean.empty_selection',
	'clean.entropy_unavailable': 'errors.clean.entropy_unavailable',
	'clean.clock_range': 'errors.clean.clock_range',
	'clean.purge_mismatch': 'errors.clean.purge_mismatch',
	'clean.trash_unavailable': 'errors.clean.trash_unavailable',
	'clean.trash_item_missing': 'errors.clean.trash_item_missing',
	'clean.history_unwritable': 'errors.clean.history_unwritable'
} as const satisfies Record<ErrorCode, ErrorKey>;

function keyForCode(code: ErrorCode): ErrorKey {
	return KEY_FOR_CODE[code];
}

describe('types d’erreur générés (ticket #35)', () => {
	it('associe chaque ErrorCode à son ErrorKey', () => {
		expect.hasAssertions();
		const error: AppError = {
			code: 'desktop.not_implemented',
			key: keyForCode('desktop.not_implemented'),
			params: { command: 'get_settings' }
		};
		expect(error.key).toBe(`errors.${error.code}`);
	});
});
