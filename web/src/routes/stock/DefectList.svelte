<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import Defects from './Defects.svelte';
	import { readDefects, type listDefects } from './defects.js';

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

	let failure = $state<string>();

	async function update({ item }: components['schemas']['StockDetail']) {
		variants = variants.map((variant) => (variant.id === item.id ? item : variant));
		try {
			defects = await readDefects(list.query);
		} catch (error) {
			failure = ApiError.message(error);
		}
	}
</script>

<Section title={list.group?.name ?? m.stock_defective_products()}>
	{#snippet actions()}
		{#if list.group}
			<Button
				variant="ghost"
				data-sveltekit-replacestate
				href={resolve('/stock?tab=products&defects=all')}
			>
				{m.stock_all_defects()}
			</Button>
		{/if}
		<Button variant="ghost" onclick={onclose}><XIcon />{m.close()}</Button>
	{/snippet}
	{#if failure}
		<p class="p-4" role="alert">{failure}</p>
	{:else}
		<Defects
			listing
			productId={list.query.product_id}
			{variants}
			{defects}
			environmentId={list.query.environment_id}
			{autosave}
			onchange={update}
		/>
	{/if}
</Section>
