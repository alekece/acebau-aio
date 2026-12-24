<script lang="ts">
	import CalendarIcon from '@lucide/svelte/icons/calendar';
	import BanknoteIcon from '@lucide/svelte/icons/banknote';
	import ClockIcon from '@lucide/svelte/icons/clock';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import WalletIcon from '@lucide/svelte/icons/wallet';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import { onDestroy } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { authorities, periodLabel } from '../declarations/declarations.js';

	type PendingReturn = components['schemas']['PendingReturn'];
	type Authority = PendingReturn['authority'];

	const declarationAuthorities = ['tva', 'urssaf'] as const;
	const taskClass =
		'h-auto min-h-15 w-full justify-start gap-3 rounded-none border-0 border-b border-border px-0.5 text-left whitespace-normal last:border-b-0';

	let { actions }: { actions: components['schemas']['PendingActions'] } = $props();
	const pendingReturns = $derived(
		actions.declarations.toSorted((a, b) => b.period.localeCompare(a.period))
	);
	const overdue = $derived(actions.overdue.length);
	const missing = $derived(actions.missing_evidence.length);
	const count = $derived(actions.unclassified);
	const suggestions = $derived(actions.suggestions);
	const invoice_id = $derived(overdue === 1 ? actions.overdue[0] : undefined);
	const purchase_id = $derived(missing === 1 ? actions.missing_evidence[0] : undefined);
	let customer = $state('');
	let supplier = $state('');
	$effect(() => {
		const request = new AbortController();
		const signal = request.signal;
		Promise.all([
			invoice_id
				? ApiError.unwrap(
						api.GET('/api/invoices/{invoice_id}', { params: { path: { invoice_id } }, signal })
					)
				: undefined,
			purchase_id
				? ApiError.unwrap(
						api.GET('/api/purchases/{purchase_id}', { params: { path: { purchase_id } }, signal })
					)
				: undefined
		]).then(
			([invoice, purchase]) => {
				if (signal.aborted) return;
				customer = invoice?.issued.customer ?? '';
				supplier = purchase?.payment.supplier ?? '';
			},
			(reason: unknown) => {
				if (!signal.aborted) error = ApiError.message(reason);
			}
		);
		return () => request.abort();
	});
	const controller = new AbortController();
	onDestroy(() => controller.abort());
	let busy = $state(false);
	let error = $state('');
	const href = (id: number) => resolve('/declarations/[id]', { id: String(id) });
	function returnAction(row: PendingReturn) {
		const label =
			row.status === 'preparing'
				? m.overview_prepare
				: row.status === 'payment_due'
					? m.overview_pay
					: m.overview_credit;
		return label({ authority: authorities[row.authority]() });
	}

	function authorityIcon(authority: Authority) {
		return authority === 'tva' ? BanknoteIcon : CalendarIcon;
	}

	async function prepare(row: PendingReturn) {
		if (busy) return;
		busy = true;
		error = '';
		const signal = controller.signal;
		try {
			const result = await ApiError.unwrap(api.POST('/api/declarations', { body: {}, signal }));
			if (signal.aborted) return;
			const record = result.declarations.find(
				(d) => d.period === row.period && d.authority === row.authority
			);
			if (record) await goto(href(record.id));
			else error = m.declaration_none_for_month();
		} catch (reason) {
			if (!signal.aborted) error = ApiError.message(reason);
		} finally {
			busy = false;
		}
	}
</script>

{#snippet taskLabel(Icon: typeof ClockIcon, label: string, detail?: string, grouped = false)}
	<Icon class="text-muted-foreground" />
	<span class="min-w-0 flex-1 wrap-anywhere">
		{label}
		{#if detail}
			<span class="mt-1 block text-xs font-normal text-muted-foreground first-letter:uppercase">
				{detail}
			</span>
		{/if}
	</span>
	{#if grouped}
		<ChevronDownIcon class="size-3.5 text-muted-foreground" />
	{:else}
		<ChevronRightIcon class="size-3.5 text-muted-foreground" />
	{/if}
{/snippet}

{#snippet task(
	id: string,
	Icon: typeof ClockIcon,
	label: string,
	url?: string,
	detail?: string,
	onclick?: () => void
)}
	<Button
		id={'overview-' + id}
		variant="ghost"
		href={url}
		{onclick}
		aria-disabled={onclick && busy}
		class={taskClass}
	>
		{@render taskLabel(Icon, label, detail)}
	</Button>
{/snippet}
<section class="min-w-0 rounded-xl border px-4 py-3">
	<h2 class="font-semibold">{m.overview_actions()}</h2>
	<div class="mt-1">
		{#if overdue}{@render task(
				'overdue',
				ClockIcon,
				(overdue === 1 ? m.overview_overdue_one : m.overview_overdue_other)({ count: overdue }),
				resolve('/invoices?overdue'),
				invoice_id ? customer : undefined
			)}{/if}
		{#if missing}{@render task(
				'missing',
				PaperclipIcon,
				(missing === 1 ? m.purchase_missing_one : m.purchase_missing_other)({ count: missing }),
				resolve('/accounting?tab=purchases&missing_evidence'),
				purchase_id ? supplier : undefined
			)}{/if}
		{#if count}{@render task(
				'bank',
				WalletIcon,
				(count === 1 ? m.overview_movements_one : m.overview_movements_other)({ count }),
				resolve('/bank?unclassified'),
				suggestions
					? (suggestions === 1 ? m.overview_suggestions_one : m.overview_suggestions_other)({
							count: suggestions
						})
					: undefined
			)}{/if}
		{#each declarationAuthorities as authority (authority)}
			{@const rows = pendingReturns.filter((row) => row.authority === authority)}
			{#if rows.length === 1}
				{@const row = rows[0]}
				{@render task(
					authority,
					authorityIcon(authority),
					returnAction(row),
					row.id ? href(row.id) : undefined,
					periodLabel(row.period),
					row.id ? undefined : () => void prepare(row)
				)}
			{:else if rows.length > 1}
				{@const trigger = 'overview-' + authority}
				<DropdownMenu.Root>
					<DropdownMenu.Trigger id={trigger}>
						{#snippet child({ props })}
							<Button {...props} variant="ghost" class={taskClass}>
								{@render taskLabel(
									authorityIcon(authority),
									authorities[authority](),
									m.overview_returns({ count: rows.length }),
									true
								)}
							</Button>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content
						class="max-h-[min(16rem,var(--bits-dropdown-menu-content-available-height))]"
						data-overview-focus={trigger}
					>
						{#each rows as row (row.period)}
							<DropdownMenu.Item
								disabled={!row.id && busy}
								onSelect={() => (row.id ? void goto(href(row.id)) : void prepare(row))}
								class="flex-col items-start gap-0.5"
							>
								<span class="first-letter:uppercase">{periodLabel(row.period)}</span>
								<span class="text-xs text-muted-foreground">{returnAction(row)}</span>
							</DropdownMenu.Item>
						{/each}
					</DropdownMenu.Content>
				</DropdownMenu.Root>
			{/if}
		{/each}
		{#each actions.missing_settings as setting (setting)}
			{@render task(
				setting,
				SettingsIcon,
				setting === 'business_start'
					? m.declaration_missing_business_start()
					: m.declaration_missing_vat_liability(),
				resolve('/settings?tab=business')
			)}
		{/each}
		{#if !overdue && !missing && !count && !actions.declarations.length && !actions.missing_settings.length}<p
				class="py-4 text-sm text-muted-foreground"
			>
				{m.overview_none()}
			</p>{/if}
	</div>
	{#if error}<p role="alert">{error}</p>{/if}
</section>
