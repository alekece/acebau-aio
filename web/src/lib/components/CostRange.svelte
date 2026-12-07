<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	let { lowest, median, highest }: { lowest: number; median: number; highest: number } = $props();

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
</script>

<!-- The median leads; the range below shows how much the choice of machine can move it. -->
<span
	class="inline-flex flex-col items-end leading-tight"
	title={m.cost_range_hint({
		lowest: euro.format(lowest),
		median: euro.format(median),
		highest: euro.format(highest)
	})}
>
	<span class="tabular-nums">{euro.format(median)}</span>
	<span class="text-xs text-muted-foreground tabular-nums">
		{euro.format(lowest)} – {euro.format(highest)}
	</span>
</span>
