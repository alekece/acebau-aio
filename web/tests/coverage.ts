import { test as base } from '@playwright/test';
import { CoverageReport, type CoverageReportOptions } from 'monocart-coverage-reports';

export { expect } from '@playwright/test';

/** Where the coverage of the app's own sources is written, as `lcov.info` for Codecov and a summary in the console. */
export const coverageOptions: CoverageReportOptions = {
	name: 'Web coverage',
	outputDir: 'coverage',
	reports: ['lcovonly', 'console-summary'],
	entryFilter: (entry) => entry.url.startsWith('http://127.0.0.1:'),
	outputFilter: ({ sourcePath }) =>
		/^src\/.*\.(ts|js|svelte)$/.test(sourcePath) && !sourcePath.startsWith('src/lib/paraglide/')
};

/** Playwright's `test`, also recording which of the app's code each test runs. */
export const test = base.extend<{ coverage: void }>({
	coverage: [
		async ({ page }, use) => {
			await page.coverage.startJSCoverage({ resetOnNavigation: false });
			await use();
			await new CoverageReport(coverageOptions).add(await page.coverage.stopJSCoverage());
		},
		{ auto: true }
	]
});
