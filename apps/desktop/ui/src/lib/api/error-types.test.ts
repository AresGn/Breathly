import { describe, expect, it } from 'vitest';
import type { AppError, ErrorCode, ErrorKey } from './tauri.js';

function keyForCode(code: ErrorCode): ErrorKey {
	switch (code) {
		case 'desktop.not_implemented':
			return 'errors.desktop.not_implemented';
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
