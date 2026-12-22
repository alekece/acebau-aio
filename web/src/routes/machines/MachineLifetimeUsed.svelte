<script lang="ts">
	import Big from 'big.js';

	import { Progress } from '#lib/components/ui/progress/index.js';
	import { display } from '#lib/display.svelte.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import {
		lifetimeTones,
		lifetimeUsedText,
		machineHoursText,
		type Machine,
		type Model
	} from './machines.js';

	let {
		machine,
		model,
		expanded = false
	}: { machine: Machine; model?: Model; expanded?: boolean } = $props();

	const tone = $derived(
		machine.lifetime === 'ageing'
			? 'text-warning'
			: machine.lifetime === 'worn_out'
				? 'text-destructive'
				: ''
	);

	const hours = $derived.by(() => {
		if (!model) return;
		const rated = new Big(model.average_lifetime);
		const printed = new Big(machine.printed_time);
		const remaining = rated.minus(printed);
		const amounts = {
			printed: machineHoursText(printed),
			rated: machineHoursText(rated),
			remaining: machineHoursText(remaining.abs())
		};
		return {
			...amounts,
			balance: remaining.lt(0)
				? m.machine_hours_overrun({ overrun: amounts.remaining })
				: m.machine_hours_remaining(amounts),
			hint: remaining.lt(0)
				? m.machine_lifetime_overrun_hint({ ...amounts, overrun: amounts.remaining })
				: m.machine_lifetime_remaining_hint(amounts)
		};
	});
</script>

{#if expanded}
	<div class="flex flex-wrap items-baseline justify-between gap-x-2 tabular-nums">
		<span class="text-lg font-semibold {tone}">{lifetimeUsedText(machine)}</span>
		{#if hours}<span class="text-xs text-muted-foreground">{hours.balance}</span>{/if}
	</div>
	{#if machine.lifetime_used !== null}
		<div class="relative my-0.5">
			<Progress
				class="h-2"
				value={Math.min(Number(machine.lifetime_used), 1) * 100}
				tone={lifetimeTones[machine.lifetime]}
				aria-label={m.machine_lifetime_used()}
				aria-valuetext={lifetimeUsedText(machine)}
			/>
			<span
				class="absolute -top-1 h-4 w-0.5 -translate-x-1/2 bg-foreground"
				style:left={new Big(display.lifetime_warning).times(100).toFixed() + '%'}
				title={m.settings_lifetime_warning() +
					' · ' +
					lifetimeUsedText({ lifetime_used: display.lifetime_warning })}
			></span>
		</div>
	{/if}
	{#if hours}
		<div class="flex justify-between gap-2 text-xs text-muted-foreground tabular-nums">
			<span>{hours.printed}</span><span>{hours.rated}</span>
		</div>
	{/if}
{:else if hours}
	<Tooltip.Root>
		<Tooltip.Trigger
			type="button"
			class="rounded-sm outline-none focus-visible:ring-3 focus-visible:ring-ring/50 {tone}"
		>
			{lifetimeUsedText(machine)}
		</Tooltip.Trigger>
		<Tooltip.Content role="tooltip" class="max-w-64 whitespace-normal">
			{hours.hint}
		</Tooltip.Content>
	</Tooltip.Root>
{:else}
	<span class={tone}>{lifetimeUsedText(machine)}</span>
{/if}
