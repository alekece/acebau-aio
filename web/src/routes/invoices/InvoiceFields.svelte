<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { financeActivities } from '#lib/finance.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { breakdown, type Invoice } from './invoices.js';
	import InvoiceTerm from './InvoiceTerm.svelte';

	let {
		issued = $bindable(),
		gross = $bindable(),
		invoices,
		entering = false,
		collection_date = $bindable(''),
		payment_method = $bindable('')
	}: {
		issued: Invoice['issued'];
		gross?: string;
		invoices: Invoice[];
		entering?: boolean;
		collection_date?: string;
		payment_method?: string;
	} = $props();

	const customers = $derived(
		[
			...new Set(
				invoices
					.map((row) => row.issued.customer)
					.concat(issued.customer)
					.filter(Boolean)
			)
		].sort()
	);
	let activities = $state<string[]>([]);
	let error = $state('');
	let amountsError = $state('');
	const savedBreakdown = untrack(() => (entering ? undefined : JSON.stringify(breakdown(issued))));
	let shown = $state(untrack(() => (entering ? '' : issued.gross)));
	const format = $derived(
		new Intl.NumberFormat(getLocale(), {
			minimumFractionDigits: 2,
			maximumFractionDigits: 2,
			useGrouping: false
		})
	);
	const choices = $derived([...new Set([...activities, issued.activity].filter(Boolean))]);
	onMount(() => {
		financeActivities().then(
			(rows) => {
				activities = rows;
				if (entering && !issued.activity) issued.activity = rows[0] ?? '';
			},
			(reason: unknown) => (error = ApiError.message(reason))
		);
	});
	$effect(() => {
		const body = breakdown(issued);
		const complete = body.lines.every((line) => line.description && line.net && line.vat);
		amountsError = '';
		if (JSON.stringify(body) === savedBreakdown) {
			gross = issued.gross;
			shown = issued.gross;
			return;
		}
		gross = undefined;
		if (!body.net || !body.vat) {
			shown = '';
			return;
		}
		const controller = new AbortController();
		const signal = controller.signal;
		// Keep the gross preview visible while a line is still being entered.
		if (!complete) body.lines = [];
		const timer = setTimeout(() => {
			ApiError.unwrap(api.POST('/api/invoices/amounts', { body, signal })).then(
				(result) => {
					if (signal.aborted) return;
					shown = result.gross;
					if (complete && result.lines_agree) gross = result.gross;
					if (!result.lines_agree) amountsError = m.invoice_totals_mismatch();
				},
				(e: unknown) => {
					if (signal.aborted) return;
					shown = '';
					amountsError =
						e instanceof ApiError && e.code === 'invalid_input'
							? m.invoice_input_amounts()
							: ApiError.message(e);
				}
			);
		}, 150);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	});
</script>

<div class="grid min-w-0 gap-4">
	<div class="grid items-start gap-4 sm:grid-cols-2">
		<Field.Field>
			<Field.Label for="customer" required>{m.receipt_customer()}</Field.Label>
			<CreatableCombobox
				id="customer"
				options={customers}
				placeholder={m.recipe_choose()}
				required
				bind:value={issued.customer}
				oncreate={(name: string) => (issued.customer = name)}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="reference" required>{m.invoice_number()}</Field.Label>
			<Input id="reference" required bind:value={issued.reference} />
		</Field.Field>
		<Field.Field>
			<Field.Label for="activity" required>{m.receipt_activity()}</Field.Label>
			<CreatableCombobox
				id="activity"
				options={choices}
				required
				placeholder={m.recipe_choose()}
				bind:value={issued.activity}
				oncreate={!activities.length ? (name: string) => (issued.activity = name) : undefined}
			/>
		</Field.Field>
		<InvoiceTerm
			kind="sales_channel"
			bind:value={() => issued.sales_channel ?? '', (v) => (issued.sales_channel = v || null)}
			fallback={entering ? undefined : issued.source}
			preferred={issued.source}
		/>
		<Field.Field>
			<Field.Label for="issue_date" required>{m.receipt_issue()}</Field.Label><Input
				id="issue_date"
				type="date"
				required
				bind:value={issued.issue_date}
			/>
		</Field.Field>
		{#if entering}
			<Field.Field>
				<Field.Label for="collection_date" hint={m.invoice_previously_paid()}>
					{m.receipt_collection()}
				</Field.Label><Input id="collection_date" type="date" bind:value={collection_date} />
			</Field.Field>
			{#if collection_date}<InvoiceTerm kind="payment_method" bind:value={payment_method} />{/if}
		{/if}
		{#if !entering || issued.due_date}
			<Field.Field>
				<Field.Label for="due_date">{m.invoice_due()}</Field.Label>
				<Input
					id="due_date"
					type="date"
					min={issued.issue_date}
					bind:value={() => issued.due_date ?? '', (v) => (issued.due_date = v || null)}
				/>
				{#if issued.due_date && issued.due_date < issued.issue_date}<Field.Error>
						{m.invoice_invalid_due()}
					</Field.Error>{/if}
			</Field.Field>
		{/if}
	</div>
	<div class="grid grid-cols-3 gap-3 pt-1">
		{#each ['net', 'vat'] as const as key (key)}
			<Field.Field>
				<Field.Label for={key} required>
					{key === 'net' ? m.receipt_net() : m.settings_vat()}
				</Field.Label><InputGroup.Root>
					<InputGroup.Input
						id={key}
						required
						inputmode="decimal"
						bind:value={issued[key]}
					/><InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
				</InputGroup.Root>
			</Field.Field>
		{/each}
		<Field.Field>
			<Field.Label for="gross">{m.receipt_gross()}</Field.Label>
			<InputGroup.Root class="bg-muted">
				<InputGroup.Input
					id="gross"
					value={shown ? exactly(format, shown) : ''}
					class="font-medium disabled:opacity-100"
					disabled
				/><InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
			</InputGroup.Root>
		</Field.Field>
	</div>
	{#if error || amountsError}<p role="alert" class="text-destructive">
			{error || amountsError}
		</p>{/if}
</div>
