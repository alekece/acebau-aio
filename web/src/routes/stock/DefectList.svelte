<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import Defects from './Defects.svelte';
	import type { listDefects } from './defects.js';

	let {
		list,
		autosave,
		onclose
	}: {
		list: Awaited<ReturnType<typeof listDefects>>;
		autosave: Autosave;
		onclose: () => void;
	} = $props();

	let variants = $derived(list.variants);
	let defects = $derived(list.defects);

	function update({ item, defects: updated }: components['schemas']['StockDetail']) {
		variants = variants.map((variant) => (variant.id === item.id ? item : variant));
		defects = [...updated, ...defects.filter((row) => row.variant_id !== item.id)].sort(
			(a, b) => a.id - b.id
		);
	}
</script>

<Section title={list.group?.name ?? m.stock_defective_products()}>
	{#snippet actions()}
		{#if list.group}
			<Button variant="ghost" href={resolve('/stock?tab=products&defects=all')}>
				{m.stock_all_defects()}
			</Button>
		{/if}
		<Button variant="ghost" onclick={onclose}><XIcon />{m.close()}</Button>
	{/snippet}
	<Defects
		listing
		{variants}
		{defects}
		environmentId={list.environment_id}
		{autosave}
		onchange={update}
	/>
</Section>
