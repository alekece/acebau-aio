<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { categories, canPurchase, type Classify, type Transaction } from './bank.js';

	let { row, save, disabled }: { row: Transaction; save: Classify; disabled: boolean } = $props();
	const ignored = $derived(row.match.status === 'ignored');
	const personal = $derived(row.amount.startsWith('-') ? 'owner_withdrawal' : 'owner_contribution');
	function choose(value: string) {
		if (value === 'pair' && row.transfer) save(row, row.transfer);
		else if (value === 'ignored') save(row, { category: 'ignored' });
		else if (value === 'unclassified') save(row, value);
		else if (value === 'reserve_transfer' || value === personal) save(row, { category: value });
		else save(row, row.choices[Number(value)].link);
	}
</script>

<Select.Root
	type="single"
	bind:value={() => '', choose}
	disabled={disabled ||
		(!!row.payout_id && !row.choices.length && row.match.status === 'unclassified')}
>
	<Select.Trigger
		class={[
			'w-full min-w-0',
			row.match.status === 'classified' && 'data-placeholder:text-foreground'
		]}
		aria-label={m.bank_match() + ' · ' + row.description}
	>
		<span class="truncate">
			{ignored
				? m.bank_ignored()
				: row.match.label || (canPurchase(row) ? m.bank_purchase_choose() : m.bank_choose())}
		</span>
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
		{#if !row.payout_id}
			{#if row.transfer}
				<Select.Item value="pair" label={m.bank_transfer_pair()} />
			{/if}
			<Select.Item
				value="reserve_transfer"
				label={row.transfer ? m.bank_transfer_single() : categories.reserve_transfer()}
			/>
			<Select.Item value={personal} label={categories[personal]()} />
		{/if}
		{#if !ignored && !row.payout_id}
			<Select.Item value="ignored" label={m.bank_ignore()} />
		{/if}
	</Select.Content>
</Select.Root>
