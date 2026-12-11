import { CoverageReport } from 'monocart-coverage-reports';

import { coverageOptions } from './coverage.js';

/** Writes the coverage recorded by every test. */
export default async function teardown() {
	await new CoverageReport(coverageOptions).generate();
}
