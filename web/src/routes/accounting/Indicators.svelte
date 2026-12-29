<script lang="ts">
	import { today } from '@internationalized/date';
	import SwatchDot from '#lib/components/SwatchDot.svelte';

	import ChartIcon from '@lucide/svelte/icons/chart-column';
	import ClockIcon from '@lucide/svelte/icons/clock';
	import ReceiptIcon from '@lucide/svelte/icons/receipt-text';
	import WalletIcon from '@lucide/svelte/icons/wallet';
	import BanknoteIcon from '@lucide/svelte/icons/banknote';
	import PercentIcon from '@lucide/svelte/icons/percent';
	import Big from 'big.js';
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { periodLabel } from '../declarations/declarations.js';
	import { money } from './book.js';
	let {
		data,
		activity,
		period
	}: { data: components['schemas']['AccountingOverview']; activity: string; period: string } =
		$props();
	const t = $derived(data.totals);
	const current = today('UTC').set({ day: 1 }).toString();
	const awaiting = $derived(
		t.unfiled === 1 &&
			t.complete_months === t.months - 1 &&
			data.monthly.some((row) => row.period === current && row.indicators.unfiled)
	);
	const pending = $derived(m.overview_awaiting_return({ period: periodLabel(current, true) }));
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});
	const ratio = $derived(
		t.contribution_ratio == null ? '—' : exactly(percent, t.contribution_ratio)
	);
	const amount = (value?: string | null) => (value == null ? '—' : money(value));
	const charges = {
		social_contributions: m.urssaf_contributions,
		training: m.urssaf_training,
		versement_liberatoire: m.urssaf_tax
	};
	const keys = Object.keys(charges) as (keyof typeof charges)[];
	const expenses = $derived([t.costs, ...keys.map((k) => t[k])]);
	const colors = ['var(--primary)', 'var(--info)', 'var(--warning)', 'var(--success)'];
	const ring = $derived.by(() => {
		if (t.net_income == null) return;
		const total = expenses.reduce<Big>((sum, v) => sum.plus(v ?? 0), new Big(0));
		if (total.eq(0)) return;
		let end = new Big(0);
		return expenses
			.map((v, i) => {
				const start = end;
				end = end.plus(new Big(v ?? 0).times(100).div(total));
				return colors[i] + ' ' + start.toString() + '% ' + end.toString() + '%';
			})
			.join(',');
	});
	const card =
		'block min-w-0 h-auto rounded-xl border border-border px-3.5 py-4 text-left text-xs whitespace-normal';
	const invoices = $derived(
		resolve('/accounting') +
			'?' +
			new URLSearchParams({ tab: 'invoices', outstanding: '', activity, period }).toString()
	);
	const collected = $derived(
		resolve('/accounting') +
			'?' +
			new URLSearchParams({ tab: 'invoices', collected: period || 'all', activity }).toString()
	);
	const filings = (authority: 'tva' | 'urssaf') =>
		resolve('/declarations') +
		'?' +
		new URLSearchParams(
			activity ? { authority, period } : { authority, status: 'paid', paid: period }
		).toString();
</script>

{#snippet figure(Icon: typeof ClockIcon, label: string, value: string, detail: string)}
	<span class="flex items-center justify-between gap-1 font-medium">
		{label}<Icon class="size-4 text-muted-foreground" />
	</span>
	<strong
		class="mt-2 block text-xl font-bold tracking-tight wrap-anywhere tabular-nums min-[1440px]:text-[22px]"
	>
		{value}
	</strong>
	<span class="mt-1.5 block font-normal text-muted-foreground">{detail}</span>
{/snippet}
{#snippet line(name: string, value: string, color?: string)}
	<div class="flex justify-between gap-2 py-1">
		<dt>
			{#if color}<SwatchDot {color} class="mr-2" />{/if}{name}
		</dt>
		<dd class="text-right tabular-nums">{value}</dd>
	</div>
{/snippet}
<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-6">
	<Button href={collected} variant="ghost" class={card}>
		{@render figure(
			ChartIcon,
			m.urssaf_turnover(),
			money(t.turnover),
			(t.receipts === 1 ? m.overview_receipts_one : m.overview_receipts_other)({
				count: t.receipts
			})
		)}
	</Button>
	<Dialog.Root>
		<Dialog.Trigger>
			{#snippet child({ props })}<Button {...props} variant="ghost" class={card}>
					{@render figure(
						WalletIcon,
						m.overview_net(),
						amount(t.net_income),
						t.monthly_average == null
							? awaiting
								? pending
								: m.overview_incomplete()
							: m.overview_average({ amount: money(t.monthly_average) })
					)}
				</Button>{/snippet}
		</Dialog.Trigger>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{m.overview_net()}</Dialog.Title><Dialog.Description>
					{m.overview_reported()}
				</Dialog.Description>
			</Dialog.Header>
			<Dialog.Body>
				{#if ring}<div
						class="mx-auto mb-4 size-28 rounded-full p-5"
						style:background={'conic-gradient(' + ring + ')'}
					>
						<div class="size-full rounded-full bg-popover"></div>
					</div>{/if}
				<dl>
					<div class="mb-3 border-b pb-3 font-semibold">
						{@render line(m.urssaf_turnover(), money(t.turnover))}
					</div>
					{@render line(m.overview_costs(), money(t.costs), colors[0])}
					{#each keys as key, i (key)}{@render line(
							charges[key](),
							amount(t[key]),
							colors[i + 1]
						)}{/each}
					<div class="mt-3 border-t pt-3 font-semibold">
						{@render line(m.overview_net(), amount(t.net_income))}
					</div>
					{#if t.net_income == null}
						<p class={awaiting ? 'text-muted-foreground' : 'text-warning'}>
							{awaiting ? pending : m.overview_incomplete()}
						</p>
						{#if t.unfiled && !awaiting}{@render line(m.overview_unfiled(), String(t.unfiled))}{/if}
						{#if t.complete_income != null}{@render line(
								m.overview_partial({ count: t.complete_months }),
								money(t.complete_income)
							)}{/if}
					{/if}
					{#if activity && !new Big(t.shared).eq(0)}{@render line(
							m.overview_shared(),
							money(t.shared)
						)}{/if}
				</dl>
			</Dialog.Body>
		</Dialog.Content>
	</Dialog.Root>
	<Button id="overview-outstanding" href={invoices} variant="ghost" class={card}>
		{@render figure(
			ClockIcon,
			m.overview_outstanding(),
			money(t.outstanding),
			(t.invoices === 1 ? m.overview_pending_one : m.overview_pending_other)({ count: t.invoices })
		)}
	</Button>
	<Button href={filings('tva')} variant="ghost" class={card}>
		{@render figure(
			ReceiptIcon,
			activity ? m.overview_collected() : m.overview_vat(),
			money(t.vat),
			t.vat_payments == null ? m.overview_before() : m.finance_open_returns()
		)}
	</Button>
	<Button href={filings('urssaf')} variant="ghost" class={card}>
		{@render figure(
			BanknoteIcon,
			activity ? m.overview_charges() : m.overview_urssaf(),
			amount(t.urssaf),
			t.urssaf_payments == null ? m.overview_reported() : m.finance_open_returns()
		)}
	</Button>
	<Dialog.Root>
		<Dialog.Trigger>
			{#snippet child({ props })}<Button {...props} variant="ghost" class={card}>
					{@render figure(PercentIcon, m.overview_ratio(), ratio, m.overview_base())}
				</Button>{/snippet}
		</Dialog.Trigger>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{m.overview_ratio()} · {ratio}</Dialog.Title><Dialog.Description>
					{m.overview_excluded()}
				</Dialog.Description>
			</Dialog.Header>
			<Dialog.Body>
				{#each data.monthly as row (row.period)}
					<section class="mb-4 border-t pt-2">
						<h3 class="font-semibold capitalize">{periodLabel(row.period)}</h3>
						{#if row.indicators.unfiled}<p>
								{row.period === current ? pending : m.overview_unfiled()}
							</p>
						{:else}
							{#each activity ? row.activities : [row.indicators, ...row.activities] as entry ('activity' in entry ? entry.activity : null)}
								<h4 class="mt-2 font-medium">
									{'activity' in entry ? entry.activity : m.urssaf_company()}
								</h4>
								{#if entry.declared == null || keys.some((k) => entry[k] == null)}<p
										class="text-muted-foreground"
									>
										{m.overview_incomplete()}
									</p>{/if}
								<dl>
									{@render line(m.urssaf_declared(), amount(entry.declared))}
									{#each keys as key (key)}{@render line(charges[key](), amount(entry[key]))}{/each}
								</dl>
							{:else}<p>{m.overview_incomplete()}</p>{/each}
						{/if}
					</section>
				{/each}
			</Dialog.Body>
		</Dialog.Content>
	</Dialog.Root>
</div>
