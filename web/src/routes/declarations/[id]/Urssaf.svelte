<script lang="ts">
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { shown, statuses } from '../declarations.js';
	import type { Detail } from './urssaf.js';
	import Turnover from './Turnover.svelte';
	import Statement from './Statement.svelte';

	let { detail, title }: { detail: Detail; title: string } = $props();
	const row = $derived(detail.declaration);
</script>

<div class="space-y-6 text-sm">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-3">
			<h1 class="text-xl font-semibold">{title}</h1>
			<Badge
				variant={row.status === 'preparing' ? 'info' : statuses[row.status].variant}
				class="rounded-md text-xs"
			>
				{shown(row, 'status')}
			</Badge>
		</div>
	</div>
	<Statement {row} lines={detail.current} />
	{#if detail.sources_changed}
		<p role="status" class="font-medium">{m.declaration_changed()}</p>
	{/if}
	<Turnover lines={detail.filed ?? detail.current} figures={row.figures} filed={!!detail.filed} />
	{#if detail.sources_changed && detail.filed}
		<details class="space-y-4">
			<summary class="cursor-pointer font-semibold">{m.urssaf_current()}</summary>
			<Turnover lines={detail.current} />
		</details>
	{/if}
</div>
