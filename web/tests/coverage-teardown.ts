import { CoverageReport } from 'monocart-coverage-reports';

import { coverageOptions } from './coverage.js';

/** Writes the coverage recorded by every test. */
export default async function teardown() {
	try {
		await new CoverageReport(coverageOptions).generate();
	} catch (error) {
		console.warn('Could not generate the web coverage report', error);
	}
}
