import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const here = path.dirname(fileURLToPath(import.meta.url));
const probe = path.join(here, 'freeze-prototype-invoke-probe.mjs');

describe('freezePrototype + invoke (ticket #34)', () => {
	it('appelle invoke après Object.freeze(Object.prototype) sans TypeError', () => {
		expect.hasAssertions();
		const result = spawnSync(process.execPath, [probe], {
			encoding: 'utf8',
			cwd: path.join(here, '../../..')
		});
		expect(result.status, result.stderr || result.stdout).toBe(0);
	});
});
