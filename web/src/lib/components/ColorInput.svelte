<script lang="ts">
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import SwatchDot from './SwatchDot.svelte';

	let {
		value = $bindable(),
		id,
		label,
		onchange
	}: {
		/** A solid shade or a gradient with two to four colours. */
		value: string;
		id: string;
		label: string;
		onchange?: () => void;
	} = $props();

	const modes = [
		{ value: 'solid', label: m.shade_solid },
		{ value: 'to right', label: m.shade_horizontal },
		{ value: 'to bottom right', label: m.shade_diagonal }
	];
	const gradient = $derived(/^linear-gradient\((to right|to bottom right), (.*)\)$/.exec(value));
	const mode = $derived(gradient?.[1] ?? 'solid');
	const stops = $derived(gradient?.[2].split(', ') ?? [value]);

	function setShade(direction: string, colours: string[]) {
		value =
			direction === 'solid' ? colours[0] : `linear-gradient(${direction}, ${colours.join(', ')})`;
		onchange?.();
	}
</script>

<div class="flex flex-wrap items-center gap-1">
	<Select.Root
		type="single"
		value={mode}
		onValueChange={(direction: string) =>
			setShade(direction, stops.length === 1 ? [stops[0], stops[0]] : stops)}
	>
		<Select.Trigger aria-label={m.shade_mode({ label })}>
			{modes.find((option) => option.value === mode)?.label()}
		</Select.Trigger>
		<Select.Content>
			{#each modes as option (option.value)}
				<Select.Item value={option.value} label={option.label()} />
			{/each}
		</Select.Content>
	</Select.Root>
	{#if gradient}
		<Select.Root
			type="single"
			value={String(stops.length)}
			onValueChange={(count: string) =>
				setShade(
					mode,
					Array.from(
						{ length: Number(count) },
						(_, index) => stops[index] ?? stops[stops.length - 1]
					)
				)}
		>
			<Select.Trigger aria-label={m.shade_stop_count({ label })}>{stops.length}</Select.Trigger>
			<Select.Content>
				{#each [2, 3, 4] as count (count)}
					<Select.Item value={String(count)} label={String(count)} />
				{/each}
			</Select.Content>
		</Select.Root>
		<SwatchDot color={value} />
	{/if}
	{#each stops as stop, index (index)}
		<Input
			id={index ? `${id}-${index + 1}` : id}
			type="color"
			class="w-12 shrink-0 cursor-pointer p-1"
			aria-label={gradient ? m.shade_stop({ label, index: index + 1 }) : label}
			value={stop}
			onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
				setShade(
					mode,
					stops.map((colour, position) => (position === index ? event.currentTarget.value : colour))
				)}
		/>
	{/each}
</div>
