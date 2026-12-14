import { defineConfig, devices } from '@playwright/test';

const PORT = 4173;

// Headless browser tests of the built app; each test fakes the API with `page.route` and records its coverage.
export default defineConfig({
	testDir: 'tests',
	globalSetup: './tests/coverage-setup.ts',
	globalTeardown: './tests/coverage-teardown.ts',
	fullyParallel: true,
	forbidOnly: !!process.env.CI,
	retries: process.env.CI ? 1 : 0,
	reporter: process.env.CI ? 'github' : 'list',
	use: {
		baseURL: `http://127.0.0.1:${PORT}`,
		headless: true,
		trace: 'retain-on-failure'
	},
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: {
		command: `pnpm build --sourcemap && pnpm preview --host 127.0.0.1 --port ${PORT} --strictPort`,
		url: `http://127.0.0.1:${PORT}`,
		reuseExistingServer: !process.env.CI,
		timeout: 120_000
	}
});
