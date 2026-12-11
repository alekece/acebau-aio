import { test as base } from '@playwright/test';
import { CoverageReport, type CoverageReportOptions } from 'monocart-coverage-reports';

import { compile } from 'svelte/compiler';
import ts from 'typescript';

export { expect } from '@playwright/test';

const appSource = (path: string) =>
	/\.(ts|js|svelte)$/.test(path) && !path.endsWith('.d.ts') && !path.includes('src/lib/paraglide/');

/** Compiles a source no test loaded, with its source map, so its lines count as uncovered. */
function compileUntested(entry: { url: string; source: string; sourceMap?: unknown }) {
	const filename = new URL(entry.url).pathname;
	if (filename.endsWith('.svelte')) {
		const { js } = compile(entry.source, { filename, generate: 'client' });
		js.map.sources = [filename];
		entry.source = js.code;
		entry.sourceMap = js.map;
	} else {
		const { outputText, sourceMapText } = ts.transpileModule(entry.source, {
			fileName: filename,
			compilerOptions: {
				module: ts.ModuleKind.ESNext,
				target: ts.ScriptTarget.ESNext,
				sourceMap: true
			}
		});
		entry.sourceMap = {
			...JSON.parse(sourceMapText!),
			sources: [filename],
			sourcesContent: [entry.source]
		};
		entry.source = outputText;
	}
	return Promise.resolve();
}

/**
 * Where the coverage of the app's own sources is written, as `lcov.info` for Codecov and a summary in the console.
 * Sources no test loads count as uncovered.
 */
export const coverageOptions: CoverageReportOptions = {
	name: 'Web coverage',
	outputDir: 'coverage',
	reports: ['lcovonly', 'console-summary'],
	entryFilter: (entry) => entry.url.startsWith('http://127.0.0.1:'),
	outputFilter: ({ sourcePath }) => sourcePath.startsWith('src/') && appSource(sourcePath),
	all: { dir: ['./src'], filter: appSource, transformer: compileUntested }
};

/** Playwright's `test`, also recording which of the app's code each test runs. */
export const test = base.extend<{ coverage: void }>({
	coverage: [
		async ({ page }, use) => {
			// Coverage is informative: failing to record it never fails a test.
			const recording = await page.coverage.startJSCoverage({ resetOnNavigation: false }).then(
				() => true,
				(error) => (console.warn('Could not start recording the web coverage', error), false)
			);
			await use();
			if (!recording) return;
			try {
				await new CoverageReport(coverageOptions).add(await page.coverage.stopJSCoverage());
			} catch (error) {
				console.warn('Could not record the web coverage', error);
			}
		},
		{ auto: true }
	]
});
