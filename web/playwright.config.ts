import { defineConfig, devices } from '@playwright/test';
import { checkoutPort } from './tests/port';

// Outside CI the port derives from the checkout's path, so checkouts running side by side each serve their own build.
const PORT = process.env.CI ? 4173 : checkoutPort(process.cwd());

// `PLAYWRIGHT_EVIDENCE` records a screenshot, a video and a trace of every test.
const EVIDENCE = !!process.env.PLAYWRIGHT_EVIDENCE;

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
		headless: true,
		trace: EVIDENCE ? 'on' : 'retain-on-failure',
		screenshot: EVIDENCE ? 'on' : 'off',
		video: EVIDENCE ? 'on' : 'off'
	},
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: {
		command: `pnpm build --sourcemap && pnpm preview --host 127.0.0.1 --port ${PORT} --strictPort`,
		url: `http://127.0.0.1:${PORT}`,
		reuseExistingServer: false,
		timeout: 120_000
	}
});
