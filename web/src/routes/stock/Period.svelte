<script lang="ts">
	import { periods, type Period } from './stock.svelte.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	let { days, onchange }: { days: Period; onchange: (period: Period) => void } = $props();
</script>

<Select.Root
	type="single"
	value={days}
	onValueChange={(value: string) => {
		if (value) onchange(value as Period);
	}}
>
	<Select.Trigger size="sm" aria-label={m.stock_period()}>
		{m.stock_days({ count: days })}
	</Select.Trigger>
	<Select.Content>
		{#each periods as value (value)}
			<Select.Item {value} label={m.stock_days({ count: value })} />
		{/each}
	</Select.Content>
</Select.Root>
