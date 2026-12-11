import { test as base } from '@playwright/test';
import { CoverageReport, type CoverageReportOptions } from 'monocart-coverage-reports';
import { compile } from 'svelte/compiler';
import ts from 'typescript';

export { expect } from '@playwright/test';

interface UntestedEntry {
	url: string;
	source: string;
	sourceMap?: unknown;
}

function transformUntested(entry: UntestedEntry): Promise<void> {
	const filename = new URL(entry.url).pathname;
	if (filename.endsWith('.svelte')) {
		const result = compile(entry.source, { filename, generate: 'client' });
		entry.source = result.js.code;
		result.js.map.sources = [filename];
		entry.sourceMap = result.js.map;
	} else {
		const result = ts.transpileModule(entry.source, {
			fileName: filename,
			compilerOptions: {
				module: ts.ModuleKind.ESNext,
				sourceMap: true,
				target: ts.ScriptTarget.ESNext
			}
		});
		entry.source = result.outputText;
		entry.sourceMap = JSON.parse(result.sourceMapText ?? '{}') as object;
	}

	return Promise.resolve();
}

/** Where the coverage of the app's own sources is written, as `lcov.info` for Codecov and a summary in the console. */
export const coverageOptions: CoverageReportOptions = {
	name: 'Web coverage',
	outputDir: 'coverage',
	reports: ['lcovonly', 'console-summary'],
	entryFilter: (entry) => entry.url.startsWith('http://127.0.0.1:'),
	outputFilter: ({ sourcePath }) =>
		/^src\/.*\.(ts|js|svelte)$/.test(sourcePath) && !sourcePath.startsWith('src/lib/paraglide/'),
	all: {
		dir: ['./src'],
		filter: (filePath) =>
			/\.(ts|svelte)$/.test(filePath) &&
			!filePath.endsWith('.d.ts') &&
			!filePath.includes('/src/lib/paraglide/'),
		transformer: transformUntested
	}
};

/** Playwright's `test`, also recording which of the app's code each test runs. */
export const test = base.extend<{ coverage: void }>({
	coverage: [
		async ({ page }, use) => {
			let recording = false;
			try {
				await page.coverage.startJSCoverage({ resetOnNavigation: false });
				recording = true;
			} catch (error) {
				console.warn('Could not start web coverage collection', error);
			}

			try {
				await use();
			} finally {
				if (recording) {
					try {
						const coverage = await page.coverage.stopJSCoverage();
						await new CoverageReport(coverageOptions).add(coverage);
					} catch (error) {
						console.warn('Could not collect web coverage', error);
					}
				}
			}
		},
		{ auto: true }
	]
});
