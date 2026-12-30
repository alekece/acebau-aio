<script lang="ts">
	import { onMount } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import { getLocalTimeZone, today } from '@internationalized/date';
	import Proofs from './Proofs.svelte';
	import { refreshAll } from '$app/navigation';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { shown, type Declaration } from '../declarations.js';
	import { reportedCategories, categories, charges, type Charges, type Lines } from './urssaf.js';
	import { boxes, order, type Calculation } from './ca3.js';
	import { money } from '../../accounting/book.js';
	let {
		row,
		lines,
		calculation,
		refund,
		onclose,
		onsaved = refreshAll
	}: {
		row: Declaration;
		lines: Lines;
		calculation?: Calculation;
		refund?: string | null;
		onclose: () => void;
		onsaved?: () => Promise<void>;
	} = $props();
	const filing = $derived(row.status === 'preparing');
	let attached = $state(false);
	const needsProof = $derived(filing && !attached && !row.filing_receipt_ids.length);
	let result = $state<components['schemas']['ReceiptPreview']>();
	const preview = $derived(typeof result === 'object' ? result.recognized : undefined);
	const relevant = $derived(preview ? categories : reportedCategories(lines));
	const pending = $derived(filing && !needsProof && !result);
	async function readProof() {
		error = '';
		result = undefined;
		try {
			result = await ApiError.unwrap(
				api.GET('/api/declarations/{id}/filing-preview', { params: { path: { id: row.id } } })
			);
		} catch (e) {
			error = ApiError.message(e);
		}
	}
	onMount(() => {
		if (filing && !needsProof) void readProof();
	});
	const visibleBoxes = $derived(
		order.filter((key) =>
			preview
				? preview.figures[key] !== undefined
				: calculation?.fields.some((box) => box.field === key) ||
					((key === '26' || key === '27') && calculation?.estimate.balance?.startsWith('-'))
		)
	);
	const extraBoxes = $derived(order.filter((key) => !visibleBoxes.includes(key)));
	const title = $derived(
		filing ? m.declaration_file() : refund ? m.ca3_receive() : m.declaration_pay()
	);
	const activities = $derived(
		lines.urssaf?.flatMap((group) => group.activities.map((item) => item.activity)) ?? []
	);
	let attaching = $state(false);
	const form = $props.id();

	function close() {
		if (saving || attaching) return;
		onclose();
		if (attached) void onsaved();
	}
	let saving = $state(false);
	let error = $state('');

	async function save(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
		event.preventDefault();
		if (saving || attaching || needsProof || pending || result === 'mismatch') return;
		saving = true;
		error = '';
		const data = new FormData(event.currentTarget);
		const read = (key: string) => {
			const value = data.get(key);
			return typeof value === 'string' ? value.trim().replace(',', '.') : '';
		};
		const params = { path: { id: row.id } };
		try {
			if (filing && calculation) {
				const figures = order
					.map((field) => ({ field, amount: read(field) }))
					.filter((item) => item.amount);
				await ApiError.unwrap(
					api.POST('/api/declarations/{id}/filing', {
						params,
						body: { filing_date: read('date'), amount: read('amount'), figures }
					})
				);
			} else if (filing) {
				const reported: Charges[] = [];
				[undefined, ...activities].forEach((activity, index) => {
					const entry: Charges = { activity };
					for (const { field } of charges) {
						const amount = read(field + index);
						if (amount) entry[field] = amount;
					}
					if (charges.some(({ field }) => entry[field] != null)) reported.push(entry);
				});
				await ApiError.unwrap(
					api.POST('/api/declarations/{id}/filing', {
						params,
						body: {
							filing_date: read('date'),
							amount: read('amount'),
							figures: categories
								.map(({ field }) => ({ field, amount: read(field) }))
								.filter((item) => item.amount),
							urssaf_charges: reported.length ? reported : undefined
						}
					})
				);
			} else {
				await ApiError.unwrap(
					api.POST('/api/declarations/{id}/settlement', {
						params,
						body: refund ? { credit: read('date') } : { payment: read('date') }
					})
				);
			}
			onclose();
			await onsaved();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			saving = false;
		}
	}
</script>

{#snippet amount(name: string, label: string, value?: string)}
	<Field.Field class="justify-end">
		<Field.Label for={name} required={value !== undefined}>{label}</Field.Label>
		<InputGroup.Root>
			<InputGroup.Input
				id={name}
				{name}
				inputmode="decimal"
				{value}
				required={value !== undefined}
			/>
			<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
		</InputGroup.Root>
	</Field.Field>
{/snippet}

{#snippet breakdown(index: number)}
	<div class="grid gap-3 sm:grid-cols-3">
		{#each charges as charge (charge.field)}
			{@render amount(
				charge.field + index,
				charge.label(),
				index === 0 ? preview?.[charge.field]?.toString() : undefined
			)}
		{/each}
	</div>
{/snippet}

<Dialog.Root
	open
	onOpenChange={(value: boolean) => {
		if (!value) close();
	}}
>
	<Dialog.Content class={filing ? 'sm:max-w-2xl' : ''}>
		<Dialog.Header>
			<Dialog.Title>{needsProof ? m.declaration_attach() : title}</Dialog.Title>
			<Dialog.Description>{shown(row, 'authority')} · {shown(row, 'period')}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body class="space-y-4">
			{#if filing}
				<Proofs
					{row}
					disabled={saving || (pending && !error)}
					embedded
					bind:busy={attaching}
					onattach={() => {
						attached = true;
						void readProof();
					}}
				/>
				{#if result === 'mismatch'}<p role="alert" class="text-destructive">
						{m.declaration_mismatch()}
					</p>
				{:else if pending && error}<p role="alert" class="text-destructive">{error}</p>
				{:else if result}<p class="text-muted-foreground">
						{preview ? m.declaration_prefilled() : m.declaration_filing_check()}
					</p>{/if}
			{/if}
			{#if !needsProof && !pending && result !== 'mismatch'}
				<form id={form} onsubmit={save} class="grid gap-4" aria-busy={saving}>
					<Field.Field>
						<Field.Label for="date" required>
							{filing
								? m.declaration_filing_date()
								: refund
									? m.ca3_received()
									: m.declaration_debit()}
						</Field.Label>
						<Input
							type="date"
							id="date"
							name="date"
							value={preview ? (preview.filing_date ?? '') : today(getLocalTimeZone()).toString()}
							min={filing ? row.period : (row.filing_date ?? undefined)}
							required
						/>
					</Field.Field>
					{#if filing && calculation}
						<h3 class="font-semibold">{m.declaration_figures()}</h3>
						{#snippet fields(selected: typeof visibleBoxes)}
							<div class="grid gap-3 sm:grid-cols-2">
								{#each selected as field (field)}
									{@render amount(
										field,
										field + ' · ' + boxes[field](),
										preview
											? preview.figures[field]?.toString()
											: calculation.fields.find((item) => item.field === field)?.amount
									)}
								{/each}
							</div>
						{/snippet}
						{@render fields(visibleBoxes)}
						{#if extraBoxes.length}
							<details class="space-y-3">
								<summary class="cursor-pointer font-medium">{m.ca3_other_boxes()}</summary>
								{@render fields(extraBoxes)}
							</details>
						{/if}
						{@render amount(
							'amount',
							m.ca3_amount(),
							preview?.amount.toString() ?? calculation.estimate.balance ?? ''
						)}
						<p class="text-muted-foreground">{m.ca3_negative()}</p>
					{:else if filing}
						<h3 class="font-semibold">{m.urssaf_declared()}</h3>
						<div class="grid gap-3 sm:grid-cols-2">
							{#each relevant as category (category.field)}
								{@render amount(
									category.field,
									category.label(),
									preview?.figures[category.field]?.toString() ??
										lines.urssaf?.find((item) => item.category === category.field)?.net ??
										'0'
								)}
							{/each}
						</div>
						{#if relevant.length !== categories.length}
							<details class="space-y-3">
								<summary class="cursor-pointer font-medium">{m.urssaf_other_categories()}</summary>
								{#each categories.filter((item) => !relevant.includes(item)) as category (category.field)}
									{@render amount(category.field, category.label())}
								{/each}
							</details>
						{/if}
						{@render amount('amount', m.declaration_due(), preview?.amount.toString() ?? '')}
						<div>
							<h3 class="font-semibold">{m.declaration_figures()} · {m.urssaf_company()}</h3>
							<p class="text-muted-foreground">{m.urssaf_optional()}</p>
						</div>
						{@render breakdown(0)}
						{#if activities.length}
							<details class="space-y-3">
								<summary class="cursor-pointer font-medium">{m.urssaf_by_activity()}</summary>
								{#each activities as activity, i (activity)}
									<fieldset class="space-y-2">
										<legend class="wrap-anywhere">{activity}</legend>{@render breakdown(i + 1)}
									</fieldset>
								{/each}
							</details>
						{/if}
					{:else}
						{#if refund}<p>{m.ca3_refund()} · <strong>{money(refund)}</strong></p>{:else}
							<p>{m.declaration_paid_amount()} · <strong>{shown(row, 'amount')}</strong></p>{/if}
					{/if}
					{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
				</form>
			{/if}
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" disabled={saving || attaching} onclick={close}>
				{m.cancel()}
			</Button>{#if !needsProof && !pending && result !== 'mismatch'}<Button
					{form}
					type="submit"
					disabled={saving || attaching}
				>
					{title}
				</Button>{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
