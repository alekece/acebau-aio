<script lang="ts">
	import InvoiceAmounts from './InvoiceAmounts.svelte';
	import { onMount } from 'svelte';
	import { ApiError } from '#lib/api/errors.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { financeActivities } from '#lib/finance.js';
	import { m } from '#lib/paraglide/messages.js';
	import { type Invoice } from './invoices.js';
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
			fallback={entering ? undefined : '—'}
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
	<InvoiceAmounts bind:issued bind:gross savedGross={entering ? undefined : issued.gross} />
	{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
</div>
