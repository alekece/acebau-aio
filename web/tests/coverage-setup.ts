import { CoverageReport } from 'monocart-coverage-reports';

import { coverageOptions } from './coverage.js';

/** Starts a run without the coverage of the previous one. */
export default function setup() {
	new CoverageReport(coverageOptions).cleanCache();
}
