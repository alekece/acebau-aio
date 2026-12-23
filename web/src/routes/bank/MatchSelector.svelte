<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { categories, canPurchase, type Classify, type Transaction } from './bank.js';

	let {
		row,
		create,
		save,
		disabled
	}: { row: Transaction; create: (row: Transaction) => void; save: Classify; disabled: boolean } =
		$props();
	const ignored = $derived(row.match.status === 'ignored');
	const personal = $derived(row.amount.startsWith('-') ? 'owner_withdrawal' : 'owner_contribution');
	function choose(value: string) {
		if (value === 'purchase') create(row);
		else if (value === 'unclassified') save(row, value);
		else if (value === 'reserve_transfer' || value === personal) save(row, { category: value });
		else save(row, row.choices[Number(value)].link);
	}
</script>

<Select.Root type="single" bind:value={() => '', choose} disabled={disabled || ignored}>
	<Select.Trigger
		class="w-full min-w-0 text-foreground data-placeholder:text-foreground"
		aria-label={m.bank_match() + ' · ' + row.description}
	>
		<span class="truncate">{ignored ? '—' : row.match.label || m.bank_choose()}</span>
	</Select.Trigger>
	<Select.Content>
		{#if row.match.status !== 'unclassified'}
			<Select.Item value="unclassified" label={m.bank_unclassified()} />
		{/if}
		{#each row.choices as choice, i (choice)}
			<Select.Item value={String(i)} label={choice.details.label}>
				<div class="whitespace-normal">
					{choice.details.label}
					<div class="text-xs text-muted-foreground">{choice.reason}</div>
				</div>
			</Select.Item>
		{/each}
		{#if row.classification === 'unclassified'}
			<Select.Item value="reserve_transfer" label={categories.reserve_transfer()} />
			<Select.Item value={personal} label={categories[personal]()} />
		{/if}
		{#if canPurchase(row)}
			<Select.Item value="purchase" label={m.bank_purchase_create()}>
				+ {m.bank_purchase_create()}
			</Select.Item>
		{/if}
	</Select.Content>
</Select.Root>
