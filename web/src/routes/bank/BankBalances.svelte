<script lang="ts">
	import ChartIcon from '@lucide/svelte/icons/chart-column';
	import { parseDate } from '@internationalized/date';
	import Big from 'big.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { bookDate } from '../accounting/book.js';
	import { periodLabel } from '../declarations/declarations.js';
	import type { Bank } from './bank.js';
	import BankChart from './BankChart.svelte';

	let { accounts, history }: Pick<Bank, 'accounts' | 'history'> = $props();
	const cards = $derived(
		[...new Set(accounts.map((item) => item.currency))].flatMap((currency) => {
			const items = accounts.filter((item) => item.currency === currency);
			return [undefined, ...items].map((item) => {
				const months = history.filter(
					(row) => row.currency === currency && (row.iban ?? undefined) === item?.iban
				);
				const key = currency + (item?.iban ?? '');
				const title = item ? m.bank_account() + ' •••• ' + item.iban.slice(-4) : m.bank_balances();
				const detail = item
					? [item.bank_name, item.bic && 'BIC ' + item.bic, item.currency]
							.filter(Boolean)
							.join(' · ')
					: m.bank_all();
				return { key, currency, title, detail, months, latest: months.at(-1), item };
			});
		})
	);
	let selected = $state('');
	let period = $state('');
	const current = $derived(cards.find((card) => card.key === selected));
	const years = $derived([...new Set(current?.months.map((month) => month.period.slice(0, 4)))]);
	const series = $derived(
		current?.months.filter((month) => month.period.startsWith(period.slice(0, 4))) ?? []
	);
	function show(key: string) {
		const card = cards.find((card) => card.key === key);
		if (!card?.latest) return;
		selected = key;
		if (!card.months.some((row) => row.period === period)) period = card.latest.period;
	}
	function changeYear(year: string) {
		const months = current?.months.filter((row) => row.period.startsWith(year));
		const row = months?.find((row) => row.period.slice(5) === period.slice(5)) ?? months?.at(-1);
		if (row) period = row.period;
	}
	function format(currency: string, value: string, signed = false) {
		return exactly(
			new Intl.NumberFormat(getLocale(), {
				style: 'currency',
				currency,
				signDisplay: signed ? 'exceptZero' : 'auto'
			}),
			value
		);
	}
</script>

<section>
	<h2 class="sr-only">{m.bank_accounts()}</h2>
	<div class="grid gap-3 sm:grid-cols-[repeat(auto-fit,minmax(15rem,1fr))]">
		{#each cards as card (card.key)}
			{const { item, latest } = $derived(card)}
			{const change = $derived(latest?.change)}
			<Dialog.Root
				onOpenChange={(open) => {
					if (open) {
						period = '';
						show(card.key);
					}
				}}
			>
				<Dialog.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							disabled={!latest}
							class="flex h-auto min-w-0 flex-col items-stretch justify-start gap-3 rounded-lg border border-border p-4 text-left whitespace-normal hover:bg-muted/50"
						>
							<span class="flex items-center justify-between gap-2 font-semibold">
								{card.title}<ChartIcon class="size-4 text-muted-foreground" />
							</span>
							<strong class="text-2xl tabular-nums">
								{latest ? format(card.currency, latest.balance) : '—'}
							</strong>
							<span class="text-xs font-normal text-muted-foreground">
								{#if item}
									{card.detail}
									<span class="sr-only">
										{item.movement_count === 0
											? m.bank_none()
											: item.movement_count === 1
												? m.bank_one({ count: item.movement_count })
												: m.bank_other({ count: item.movement_count })}
									</span>
								{:else if latest && change != null}
									<span
										class={[
											'font-semibold tabular-nums',
											new Big(change).eq(0)
												? 'text-foreground'
												: new Big(change).lt(0)
													? 'text-destructive'
													: 'text-success'
										]}
									>
										{format(card.currency, change, true)}
									</span>
									{m.bank_since({
										month: periodLabel(
											parseDate(latest.period).subtract({ months: 1 }).toString(),
											true
										)
									})}
								{:else if latest}
									{m.bank_as_of({ date: bookDate(latest.through) })}
								{/if}
							</span>
						</Button>
					{/snippet}
				</Dialog.Trigger>
				<Dialog.Content class="sm:max-w-4xl">
					<Dialog.Header>
						<Dialog.Title>{m.bank_cashflow()}</Dialog.Title>
						<Dialog.Description>{current?.title} · {current?.detail}</Dialog.Description>
					</Dialog.Header>
					<Dialog.Body class="min-w-0 space-y-4">
						<div class="flex flex-wrap gap-2">
							<Select.Root type="single" value={selected} onValueChange={show}>
								<Select.Trigger aria-label={m.bank_account()}>
									{current?.item ? current.title : m.bank_all()}
								</Select.Trigger>
								<Select.Content>
									{#each cards.filter((row) => row.currency === card.currency) as choice (choice.key)}
										<Select.Item
											value={choice.key}
											label={choice.item ? choice.title : m.bank_all()}
										/>
									{/each}
								</Select.Content>
							</Select.Root>
							<Select.Root type="single" value={period.slice(0, 4)} onValueChange={changeYear}>
								<Select.Trigger aria-label={m.declaration_year()}>
									{period.slice(0, 4)}
								</Select.Trigger>
								<Select.Content>
									{#each years as year (year)}<Select.Item value={year} label={year} />{/each}
								</Select.Content>
							</Select.Root>
							<Select.Root
								type="single"
								value={period}
								onValueChange={(v: string) => {
									if (v) period = v;
								}}
							>
								<Select.Trigger class="capitalize" aria-label={m.declaration_month()}>
									{period && periodLabel(period, true)}
								</Select.Trigger>
								<Select.Content>
									{#each series as row (row.period)}<Select.Item
											value={row.period}
											label={periodLabel(row.period, true)}
										/>{/each}
								</Select.Content>
							</Select.Root>
						</div>
						{#if series.length}
							<BankChart {series} bind:period />
						{/if}
					</Dialog.Body>
				</Dialog.Content>
			</Dialog.Root>
		{:else}
			<p class="rounded-lg border p-4 text-sm text-muted-foreground">{m.bank_no_account()}</p>
		{/each}
	</div>
</section>
