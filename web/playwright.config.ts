import { resolve } from 'node:path';
import { defineConfig, devices, type PlaywrightTestConfig } from '@playwright/test';
import { checkoutPort } from './tests/port';

// Outside CI the port derives from the checkout's path, so checkouts running side by side each serve their own build.
const PORT = process.env.CI ? 4173 : checkoutPort(process.cwd());

// Local verification can record every selected test. CI records just the PR's changed files.
// Match the same absolute paths in both projects so every file runs exactly once.
const files = JSON.parse(process.env.PLAYWRIGHT_EVIDENCE_FILES || '[]') as string[];
const changed = files.map((file) => new RegExp(`^${RegExp.escape(resolve(file))}$`));
const record = { trace: 'on', screenshot: 'on', video: 'on' } as const;
const projects: PlaywrightTestConfig['projects'] = [
	{
		name: 'chromium',
		testIgnore: changed,
		use: process.env.PLAYWRIGHT_EVIDENCE ? record : { trace: 'retain-on-failure' }
	}
];
if (changed.length) {
	projects.push({
		name: 'evidence',
		testMatch: changed,
		outputDir: 'test-results/evidence',
		use: record
	});
}

// Headless browser tests of the built app, recording coverage against the real or faked API.
export default defineConfig({
	testDir: 'tests',
	globalSetup: ['./tests/coverage-setup.ts', './tests/services-setup.ts'],
	// In CI, merge the raw coverage from all shards before counting untested sources.
	globalTeardown: process.env.PLAYWRIGHT_DEFER_COVERAGE
		? undefined
		: './tests/coverage-teardown.ts',
	fullyParallel: true,
	forbidOnly: !!process.env.CI,
	retries: process.env.CI ? 1 : 0,
	workers: process.env.CI ? 4 : undefined,
	reporter: process.env.CI ? 'github' : 'list',
	use: {
		baseURL: `http://127.0.0.1:${PORT}`,
		...devices['Desktop Chrome'],
		headless: true
	},
	projects,
	webServer: {
		command: `pnpm build --sourcemap && pnpm preview --host 127.0.0.1 --port ${PORT} --strictPort`,
		url: `http://127.0.0.1:${PORT}`,
		reuseExistingServer: false,
		timeout: 120_000
	}
});
