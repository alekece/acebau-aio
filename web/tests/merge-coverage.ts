import { readdirSync } from 'node:fs';
import { CoverageReport } from 'monocart-coverage-reports';
import { coverageOptions } from './coverage.ts';

const inputDir = process.argv.slice(2);
for (const dir of inputDir) {
	if (!readdirSync(dir).some((file) => file.startsWith('coverage-') && file.endsWith('.json'))) {
		throw new Error(`Missing browser coverage in ${dir}`);
	}
}
if (!(await new CoverageReport({ ...coverageOptions, inputDir }).generate())) {
	throw new Error('Could not generate the combined web coverage report');
}
