import { writeFileSync } from 'node:fs';
import { relative } from 'node:path';
import type { FullConfig, Reporter, Suite, TestCase, TestResult } from '@playwright/test/reporter';

// The planning pass (--list) sees all tests. The execution pass records only this runner's tests.
export default class ShardReporter implements Reporter {
	private durations = new Map<string, number>();

	onBegin(config: FullConfig, suite: Suite) {
		const output = process.env.SHARD_LIST;
		if (!output) return;

		const previous = JSON.parse(process.env.TEST_DURATIONS!) as Record<string, number>;
		const times = Object.values(previous);
		const average = times.length ? times.reduce((a, b) => a + b) / times.length : 1;
		const files = new Map<string, number>();
		for (const test of suite.allTests()) {
			const file = relative(config.rootDir, test.location.file);
			files.set(file, (files.get(file) ?? 0) + (previous[test.id] ?? average));
		}

		// Assign long files first so the shorter ones can fill the gaps.
		const shards = Array.from({ length: Number(process.env.SHARD_COUNT) }, () => ({
			files: [] as string[],
			duration: 0
		}));
		for (const [file, duration] of [...files].sort((a, b) => b[1] - a[1])) {
			const shard = shards.reduce((a, b) => (a.duration <= b.duration ? a : b));
			shard.files.push(file);
			shard.duration += duration;
		}
		const selected = shards[Number(process.env.SHARD) - 1];
		if (!selected.files.length) throw new Error('Empty Playwright shard');
		writeFileSync(output, selected.files.join('\n') + '\n');
	}

	onTestEnd(test: TestCase, result: TestResult) {
		this.durations.set(test.id, result.duration);
	}

	onEnd() {
		if (!process.env.SHARD_LIST) {
			writeFileSync(
				'coverage/.cache/timings.json',
				JSON.stringify(Object.fromEntries(this.durations))
			);
		}
	}
}
