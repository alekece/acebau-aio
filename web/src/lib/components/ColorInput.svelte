<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import XIcon from '@lucide/svelte/icons/x';
	import { tick } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import IconButton from './IconButton.svelte';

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

	const gradient = $derived(/^linear-gradient\((to right|to bottom right), (.*)\)$/.exec(value));
	const stops = $derived(gradient?.[2].split(', ') ?? [value]);

	let addButton = $state<HTMLButtonElement | null>(null);

	function setStops(colours: string[]) {
		const direction = gradient?.[1] ?? 'to right';

		value =
			colours.length === 1 ? colours[0] : `linear-gradient(${direction}, ${colours.join(', ')})`;
		onchange?.();
	}

	async function removeStop(index: number) {
		setStops(stops.filter((_, position) => position !== index));
		await tick();
		addButton?.focus();
	}
</script>

<Popover.Root>
	<Popover.Trigger>
		{#snippet child({ props })}
			<Button {...props} {id} variant="outline" aria-label={label} title={label}>
				<span class="h-5 w-7 rounded-sm border border-border" style:background={value}></span>
				<ChevronDownIcon class="size-3 text-muted-foreground" />
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content aria-label={label} class="w-56 gap-3 p-3">
		<div
			class="h-8 shrink-0 rounded-sm border border-border"
			style:background={value}
			aria-hidden="true"
		></div>
		<div class="grid gap-1">
			{#each stops as stop, index (index)}
				<div class="flex items-center gap-2">
					<Input
						type="color"
						class="w-12 shrink-0 cursor-pointer p-1"
						aria-label={m.shade_stop({ label, index: index + 1 })}
						value={stop}
						onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
							setStops(
								stops.map((colour, position) =>
									position === index ? event.currentTarget.value : colour
								)
							)}
					/>
					<span class="flex-1 font-mono text-xs">{stop}</span>
					{#if stops.length > 1}
						<IconButton
							label={m.shade_remove_stop({ index: index + 1 })}
							tone="destructive"
							onclick={() => removeStop(index)}
						>
							<XIcon />
						</IconButton>
					{/if}
				</div>
			{/each}
		</div>
		<Button
			bind:ref={addButton}
			variant="outline"
			size="sm"
			aria-disabled={stops.length === 4}
			class="aria-disabled:opacity-50"
			onclick={() => stops.length < 4 && setStops([...stops, stops[stops.length - 1]])}
		>
			<PlusIcon />
			{m.shade_add_stop()}
		</Button>
	</Popover.Content>
</Popover.Root>
