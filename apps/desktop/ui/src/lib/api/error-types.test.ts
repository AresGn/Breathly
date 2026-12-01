import { describe, expect, it } from 'vitest';
import type { AppError, ErrorCode, ErrorKey } from './tauri.js';

function keyForCode(code: ErrorCode): ErrorKey {
	switch (code) {
		case 'desktop.not_implemented':
			return 'errors.desktop.not_implemented';
		case 'tasks.already_running':
			return 'errors.tasks.already_running';
		case 'tasks.unknown_id':
			return 'errors.tasks.unknown_id';
		case 'tasks.not_running':
			return 'errors.tasks.not_running';
		case 'tasks.panicked':
			return 'errors.tasks.panicked';
		case 'tasks.spawn_failed':
			return 'errors.tasks.spawn_failed';
		case 'tasks.id_exhausted':
			return 'errors.tasks.id_exhausted';
		case 'tasks.ended_without_terminal':
			return 'errors.tasks.ended_without_terminal';
	}
}

describe('types d’erreur générés (ticket #35)', () => {
	it('associe chaque ErrorCode à son ErrorKey par un switch exhaustif', () => {
		expect.hasAssertions();
		const error: AppError = {
			code: 'desktop.not_implemented',
			key: keyForCode('desktop.not_implemented'),
			params: { command: 'get_settings' }
		};
		expect(error.key).toBe(`errors.${error.code}`);
	});
});
