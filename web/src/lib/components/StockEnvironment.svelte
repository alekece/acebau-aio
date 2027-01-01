<script lang="ts">
	import type { Environment } from '../../routes/machines/machines.js';
	import { workshop } from '../../routes/stock/stock.svelte.js';
	import { selectedEnvironment } from '#lib/atelier-stock.svelte.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		environments,
		label = m.product_environment()
	}: { environments: Environment[]; label?: string } = $props();
	const environment = $derived(selectedEnvironment(environments));
</script>

{#if environments.length > 1}
	<Select.Root
		type="single"
		value={environment ? String(environment.id) : ''}
		onValueChange={(id: string) => (workshop.id = Number(id))}
	>
		<Select.Trigger aria-label={label} class="w-64 max-w-full">
			<span class="truncate">{environment?.name ?? m.stock_select_environment()}</span>
		</Select.Trigger>
		<Select.Content>
			{#each environments as entry (entry.id)}
				<Select.Item value={String(entry.id)} label={entry.name} />
			{/each}
		</Select.Content>
	</Select.Root>
{/if}
