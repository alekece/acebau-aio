<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import { resolve } from '$app/paths';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from '../accounting/book.js';
	import { reportedCategories } from './[id]/urssaf.js';
	import Warnings from './[id]/Warnings.svelte';
	import { displayBoxes } from './[id]/ca3.js';
	import { copyAmount, shown, type Declaration, type ReturnData } from './declarations.js';
	import ReturnAction from './ReturnAction.svelte';

	let {
		returns,
		inactiveVat,
		onaction,
		disabled
	}: {
		returns: ReturnData[];
		inactiveVat: boolean;
		onaction: (row: Declaration) => void;
		disabled: boolean;
	} = $props();

	function values({ detail, ca3 }: ReturnData) {
		const row = detail.declaration;
		if (row.status === 'payment_due')
			return [
				{ label: m.declaration_filing_date(), value: shown(row, 'filing_date') },
				{ label: m.declaration_due(), value: shown(row, 'amount') }
			];
		if (!ca3)
			return reportedCategories(detail.current).map(({ field, code, label }) => {
				const amount = detail.current.urssaf?.find((item) => item.category === field)?.net ?? '0';
				return { code, label: label(), value: money(amount), amount };
			});
		const estimate = ca3.current.estimate;
		const fields = displayBoxes(ca3.current)
			.filter(({ key }) => key !== '08')
			.map(({ box, key, label, amount }) => ({
				code: box.field,
				label:
					key === 'A1'
						? m.ca3_sales_short()
						: key === 'vat'
							? m.ca3_short_rate()
							: key === '22'
								? m.ca3_short_credit()
								: box.source === 'purchases'
									? m.ca3_deductible()
									: label,
				value: money(amount),
				amount
			}));
		return [
			...fields,
			{
				code: 'TD',
				label: estimate.balance?.startsWith('-') ? m.ca3_excess() : m.ca3_balance(),
				value: estimate.balance == null ? '—' : money(estimate.balance)
			}
		];
	}
</script>

{#if returns.length || inactiveVat}
	<section aria-label={m.declaration_active()} class="min-w-0 divide-y rounded-lg border">
		{#each returns as item (item.detail.declaration.id)}
			{const row = $derived(item.detail.declaration)}
			{const amounts = $derived(values(item))}
			<div
				class="grid min-w-0 grid-cols-[1fr_auto] items-center gap-y-2 py-3 md:grid-cols-[9.375rem_minmax(0,1fr)_3.75rem]"
			>
				<div class="px-3.5">
					<Button
						href={resolve('/declarations/[id]', { id: String(row.id) })}
						variant="link"
						class="h-auto p-0 text-base font-semibold text-foreground"
					>
						{shown(row, 'authority')}
					</Button>
					<p class="text-xs text-muted-foreground first-letter:uppercase">{shown(row, 'period')}</p>
				</div>
				<div
					class="col-span-2 row-start-2 grid min-w-0 grid-cols-2 gap-y-2 md:col-span-1 md:col-start-2 md:row-start-1 md:border-r lg:grid-cols-5"
				>
					{#each amounts as entry, index (index)}
						<div
							class={[
								'flex min-w-0 flex-col justify-center gap-0.5 border-l px-3',
								amounts.length === 2
									? index === 0
										? 'lg:col-span-2'
										: 'lg:col-span-3'
									: amounts.length === 3 && index > 0
										? 'lg:col-span-2'
										: amounts.length === 4 && index === 3
											? 'lg:col-span-2'
											: amounts.length === 1
												? 'lg:col-span-5'
												: ''
							]}
						>
							<div class="flex min-h-5 items-center gap-1.5 text-xs text-muted-foreground">
								{#if 'code' in entry}<Badge
										variant="secondary"
										class="h-5 rounded-md px-1.5 text-xs"
									>
										{entry.code}
									</Badge>{/if}
								<span class="wrap-anywhere">{entry.label}</span>
							</div>
							<div class="flex min-h-7 flex-wrap items-center gap-1 font-semibold tabular-nums">
								<span class="wrap-anywhere">{entry.value}</span>
								{#if 'amount' in entry && typeof entry.amount === 'string'}
									{const amount = $derived(entry.amount)}
									<IconButton
										label={m.declaration_copy({ category: entry.label })}
										class="size-7"
										onclick={() => copyAmount(amount)}
									>
										<CopyIcon />
									</IconButton>
								{/if}
							</div>
						</div>
					{/each}
				</div>
				<div class="flex justify-center px-3"><ReturnAction {row} {onaction} {disabled} /></div>
				{#if row.status === 'preparing'}
					{#if item.ca3?.current.warnings.length}
						<div class="col-span-full px-3.5"><Warnings ca3={item.ca3} /></div>
					{:else if item.detail.current.urssaf?.some((group) => !group.category)}
						<Button
							variant="link"
							class="col-span-full h-auto justify-start px-3.5 text-xs underline"
							href={resolve('/settings?tab=business')}
						>
							{m.urssaf_unassigned()}
						</Button>
					{/if}
				{/if}
			</div>
		{/each}
		{#if inactiveVat}
			<div class="flex items-center bg-muted/25 px-3.5 py-4 text-muted-foreground">
				<strong class="w-34 shrink-0 font-semibold">{m.declaration_tva()}</strong>
				<span class="border-l px-3 text-sm">{m.declaration_not_applicable()}</span>
			</div>
		{/if}
	</section>
{/if}
