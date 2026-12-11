import { CoverageReport } from 'monocart-coverage-reports';

import { coverageOptions } from './coverage.js';

/** Starts a run without the coverage of the previous one. */
export default function setup() {
	try {
		new CoverageReport(coverageOptions).cleanCache();
	} catch (error) {
		console.warn('Could not clear the web coverage cache', error);
	}
}
