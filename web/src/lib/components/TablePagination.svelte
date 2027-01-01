<script lang="ts" generics="Row">
	import { onMount } from 'svelte';
	import * as Pagination from '#lib/components/ui/pagination/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	const names = {
		stock: [m.stock_rows_one, m.stock_rows_other],
		movements: [m.stock_rows_one, m.stock_rows_other],
		bank: [m.bank_one, m.bank_other],
		invoices: [m.invoices_one, m.invoices_other],
		receipts: [m.receipts_one, m.receipts_other],
		purchases: [m.purchases_one, m.purchases_other],
		declarations: [m.declarations_one, m.declarations_other],
		products: [m.list_products_one, m.list_products_other],
		variants: [m.list_variants_one, m.list_variants_other],
		recipe: [m.list_recipe_one, m.list_recipe_other],
		machines: [m.list_machines_one, m.list_machines_other],
		attached: [m.list_machines_one, m.list_machines_other],
		models: [m.list_models_one, m.list_models_other],
		environments: [m.list_environments_one, m.list_environments_other],
		pieces: [m.list_pieces_one, m.list_pieces_other],
		profiles: [m.list_profiles_one, m.list_profiles_other],
		materials: [m.list_materials_one, m.list_materials_other],
		filaments: [m.list_filaments_one, m.list_filaments_other],
		suppliers: [m.list_suppliers_one, m.list_suppliers_other],
		sold: [m.list_sold_one, m.list_sold_other],
		offers: [m.list_offers_one, m.list_offers_other],
		files: [m.list_files_one, m.list_files_other],
		picker: [m.list_files_one, m.list_files_other],
		uses: [m.list_uses_one, m.list_uses_other],
		values: [m.settings_value_one, m.settings_value_other]
	};
	let { view, list, detail }: { view: TableView<Row>; list: keyof typeof names; detail?: string } =
		$props();

	const count = $derived(view.matching.length);
	const first = $derived((view.page - 1) * view.perPage + 1);
	const last = $derived(Math.min(view.page * view.perPage, count));
	const firstPage = $derived(
		Math.max(1, Math.min(view.page - 1, Math.ceil(count / view.perPage) - 2))
	);
	const total = $derived(names[list][count === 1 ? 0 : 1]({ count }));
	const storageKey = $derived('acebau.rows.' + list);

	onMount(() => {
		let saved = 0;
		try {
			saved = Number(localStorage.getItem(storageKey));
		} catch {
			// Local preferences are optional.
		}
		if (view.sizes.includes(saved)) view.perPage = saved;
		else if (list === 'variants') view.perPage = 5;
	});

	function resize(size: string) {
		view.perPage = Number(size);
		try {
			localStorage.setItem(storageKey, size);
		} catch {
			// Keep the choice for the current view when storage is disabled.
		}
	}
</script>

<div class="flex min-h-12 flex-wrap items-center gap-3 border-t px-3.5 py-2.5 text-xs">
	<p class="mr-auto text-muted-foreground tabular-nums" aria-live="polite">
		<span>{count > view.perPage ? m.pagination_range({ first, last, count: total }) : total}</span>
		{#if detail}
			· <span class="sm:whitespace-nowrap">{detail}</span>{/if}
	</p>
	{#if count > 5}
		<Select.Root type="single" value={String(view.perPage)} onValueChange={resize}>
			<Select.Trigger size="sm" class="text-xs" aria-label={m.settings_page_size()}>
				{m.list_per_page({ size: view.perPage })}
			</Select.Trigger>
			<Select.Content>
				{#each view.sizes as size (size)}
					<Select.Item value={String(size)} label={m.list_per_page({ size })} />
				{/each}
			</Select.Content>
		</Select.Root>
	{/if}
	{#if count > view.perPage}
		<Pagination.Root {count} perPage={view.perPage} bind:page={view.page} class="mx-0 w-auto">
			{#snippet children({ pages, currentPage })}
				<Pagination.Content class="flex-wrap gap-0.5">
					<Pagination.Item>
						<Pagination.Previous
							title={m.pagination_previous()}
							class="size-8 p-0! [&>span]:hidden"
						/>
					</Pagination.Item>
					{#each pages as page (page.key)}
						{#if page.type === 'page' && page.value >= firstPage && page.value < firstPage + 3}
							<Pagination.Item>
								<Pagination.Link
									{page}
									isActive={currentPage === page.value}
									size="icon-sm"
									class="text-xs data-[active=true]:border-transparent data-[active=true]:bg-muted data-[active=true]:shadow-none"
								/>
							</Pagination.Item>
						{/if}
					{/each}
					<Pagination.Item>
						<Pagination.Next title={m.pagination_next()} class="size-8 p-0! [&>span]:hidden" />
					</Pagination.Item>
				</Pagination.Content>
			{/snippet}
		</Pagination.Root>
	{/if}
</div>
