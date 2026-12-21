import { expect, test } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { isRunning, stackOf } from './stack';

test('a running stack is recognized across caller locales and time zones', () => {
	const directory = mkdtempSync(join(tmpdir(), 'stack-time-'));
	const stack = { ...stackOf(), directory };
	const original = { LC_ALL: process.env.LC_ALL, TZ: process.env.TZ };

	try {
		const started = execFileSync('ps', ['-o', 'lstart=', '-p', String(process.pid)], {
			encoding: 'utf8',
			env: { ...process.env, LC_ALL: 'C', TZ: 'UTC' }
		}).trim();
		const processInfo = { pid: process.pid, started };
		writeFileSync(
			join(directory, 'processes.json'),
			JSON.stringify({ api: processInfo, web: processInfo })
		);

		process.env.LC_ALL = 'fr_FR.UTF-8';
		process.env.TZ = 'Europe/Paris';
		expect(isRunning(stack)).toBe(true);
		process.env.LC_ALL = 'C';
		process.env.TZ = 'UTC';
		expect(isRunning(stack)).toBe(true);
	} finally {
		if (original.LC_ALL === undefined) delete process.env.LC_ALL;
		else process.env.LC_ALL = original.LC_ALL;
		if (original.TZ === undefined) delete process.env.TZ;
		else process.env.TZ = original.TZ;
		rmSync(directory, { recursive: true, force: true });
	}
});
