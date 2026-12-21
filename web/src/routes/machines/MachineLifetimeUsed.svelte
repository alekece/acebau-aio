<script lang="ts">
	import Big from 'big.js';

	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	import { lifetimeUsedText, SECONDS_PER_HOUR, type Machine, type Model } from './machines.js';

	let { machine, model }: { machine: Machine; model?: Model } = $props();

	const number = new Intl.NumberFormat(getLocale());
	const tone = $derived(
		machine.lifetime === 'ageing'
			? 'text-warning'
			: machine.lifetime === 'worn_out'
				? 'text-destructive'
				: ''
	);

	const hint = $derived.by(() => {
		if (!model) return;

		const rated = new Big(model.average_lifetime);
		const printed = new Big(machine.printed_time);
		const remaining = rated.minus(printed);
		const printedText = hours(printed);
		const ratedText = hours(rated);

		return remaining.lt(0)
			? m.machine_lifetime_overrun_hint({
					printed: printedText,
					rated: ratedText,
					overrun: hours(remaining.abs())
				})
			: m.machine_lifetime_remaining_hint({
					printed: printedText,
					rated: ratedText,
					remaining: hours(remaining)
				});
	});

	function hours(seconds: Big) {
		return m.model_lifetime_value({ hours: exactly(number, seconds.div(SECONDS_PER_HOUR)) });
	}
</script>

{#if hint}
	<Tooltip.Root>
		<Tooltip.Trigger
			type="button"
			class="rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50 {tone}"
		>
			{lifetimeUsedText(machine)}
		</Tooltip.Trigger>
		<Tooltip.Content role="tooltip" class="max-w-64 whitespace-normal">{hint}</Tooltip.Content>
	</Tooltip.Root>
{:else}
	<span class={tone}>{lifetimeUsedText(machine)}</span>
{/if}
