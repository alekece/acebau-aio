<script lang="ts">
	import Big from 'big.js';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import IconButton from '#lib/components/IconButton.svelte';
	import { refreshAll } from '$app/navigation';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate } from '../../accounting/book.js';
	import { type Facts, type Sale, sourceName } from './ca3.js';

	let {
		facts,
		source,
		editable = false,
		reference,
		vat,
		issue
	}: {
		facts: Facts;
		source: Sale;
		editable?: boolean;
		reference?: string | null;
		vat?: string | null;
		issue?: string;
	} = $props();
	const untaxed = $derived(vat != null && new Big(vat).eq(0));
	const labels = {
		sale_date: m.ca3_sale_date,
		supply: m.ca3_supply,
		service_timing: m.ca3_timing,
		debit_date: m.ca3_debit_date,
		zero_vat_reason: m.ca3_reason,
		evidence: m.ca3_evidence
	};
	const options = {
		supply: { goods: m.ca3_products, services: m.ca3_services },
		service_timing: { collection: m.receipt_collected, debits: m.ca3_debits },
		zero_vat_reason: {
			intra_community_supply: m.ca3_intra,
			service_outside_france: m.ca3_outside,
			other: m.ca3_another
		}
	};
	function display(key: keyof Facts, value: string) {
		if (key === 'evidence') return value;
		if (key === 'sale_date' || key === 'debit_date') return bookDate(value);
		return (
			Object.entries(options[key]).find(([id]) => id === value)?.[1]() ?? m.declaration_missing()
		);
	}
	let open = $state(false);
	let draft = $state<Facts>({});
	let saving = $state(false);
	let error = $state('');
	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		saving = true;
		error = '';
		const body = {
			...draft,
			sale_date: draft.sale_date || null,
			service_timing: draft.supply === 'services' ? draft.service_timing : null,
			debit_date:
				draft.supply === 'services' && draft.service_timing === 'debits'
					? draft.debit_date || null
					: null,
			evidence: draft.evidence?.trim() || null
		};
		try {
			if (source.invoice_id)
				await ApiError.unwrap(
					api.PATCH('/api/invoices/{invoice_id}/sale', {
						params: { path: { invoice_id: source.invoice_id } },
						body
					})
				);
			else
				await ApiError.unwrap(
					api.PATCH('/api/receipts/{receipt_id}/sale', {
						params: { path: { receipt_id: source.receipt_id! } },
						body
					})
				);
			open = false;
			await refreshAll();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			saving = false;
		}
	}
</script>

{#snippet choice(key: keyof typeof options)}
	<Field.Field>
		<Field.Label for={key}>{labels[key]()}</Field.Label>
		<Select.Root
			type="single"
			value={draft[key] ?? ''}
			onValueChange={(value: string) => (draft = { ...draft, [key]: value || null })}
		>
			<Select.Trigger class="w-full" id={key}>
				{draft[key] ? display(key, draft[key]) : m.declaration_missing()}
			</Select.Trigger>
			<Select.Content>
				<Select.Item value="" label={m.declaration_missing()} />
				{#each Object.entries(options[key]) as [value, label] (value)}
					<Select.Item {value} label={label()} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
{/snippet}

{#if editable}
	<Dialog.Root
		{open}
		onOpenChange={(value: boolean) => {
			if (!saving) {
				open = value;
				draft = { ...facts };
				error = '';
			}
		}}
	>
		<Dialog.Trigger>
			{#snippet child({ props })}<IconButton {...props} label={m.ca3_complete()}>
					<PencilIcon />
				</IconButton>{/snippet}
		</Dialog.Trigger>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{sourceName(source, reference)} · {m.ca3_complete()}</Dialog.Title>
				<Dialog.Description>{issue}</Dialog.Description>
			</Dialog.Header>
			<form onsubmit={save} class="grid gap-3">
				<Field.Field>
					<Field.Label for="sale_date">{labels.sale_date()}</Field.Label><Input
						id="sale_date"
						type="date"
						bind:value={draft.sale_date}
					/>
				</Field.Field>
				{@render choice('supply')}
				{#if !untaxed && draft.supply === 'services'}
					{@render choice('service_timing')}
					{#if draft.service_timing === 'debits'}
						<Field.Field>
							<Field.Label for="debit_date">{labels.debit_date()}</Field.Label><Input
								id="debit_date"
								type="date"
								bind:value={draft.debit_date}
							/>
						</Field.Field>
					{/if}
				{/if}
				{#if untaxed || facts.zero_vat_reason}{@render choice('zero_vat_reason')}{/if}
				<Field.Field>
					<Field.Label for="evidence">{labels.evidence()}</Field.Label><Input
						id="evidence"
						bind:value={draft.evidence}
					/>
				</Field.Field>
				{#if error}<p role="alert">{error}</p>{/if}
				<Dialog.Footer><Button type="submit" disabled={saving}>{m.save()}</Button></Dialog.Footer>
			</form>
		</Dialog.Content>
	</Dialog.Root>
{:else}
	{#each Object.keys(labels) as field (field)}
		{const key = $derived(field as keyof Facts)}
		{#if facts[key]}<div>
				<dt>{labels[key]()}</dt>
				<dd>{display(key, facts[key])}</dd>
			</div>{/if}
	{/each}
{/if}
