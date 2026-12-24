<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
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
	import { categories, charges, type Charges, type Lines } from './urssaf.js';
	import { boxes, order, type Calculation } from './ca3.js';
	import { money } from '../../accounting/book.js';
	let {
		row,
		lines,
		calculation,
		refund
	}: { row: Declaration; lines: Lines; calculation?: Calculation; refund?: string | null } =
		$props();
	const filing = $derived(row.status === 'preparing');
	const title = $derived(
		filing ? m.declaration_file() : refund ? m.ca3_receive() : m.declaration_pay()
	);
	const activities = $derived(
		lines.urssaf?.flatMap((group) => group.activities.map((item) => item.activity)) ?? []
	);
	let open = $state(false);
	let saving = $state(false);
	let error = $state('');

	async function save(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
		event.preventDefault();
		if (saving) return;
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
							figures: categories.map(({ field }) => ({ field, amount: read(field) })),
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
			open = false;
			await refreshAll();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			saving = false;
		}
	}
</script>

{#snippet amount(name: string, label: string, value?: string)}
	<Field.Field>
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
			{@render amount(charge.field + index, charge.label())}
		{/each}
	</div>
{/snippet}

<Dialog.Root
	{open}
	onOpenChange={(value: boolean) => {
		if (!saving) {
			open = value;
			error = '';
		}
	}}
>
	<Dialog.Trigger>
		{#snippet child({ props })}<Button {...props}><CheckIcon />{title}</Button>{/snippet}
	</Dialog.Trigger>
	<Dialog.Content class={filing ? 'sm:max-w-2xl' : ''}>
		<Dialog.Title>{title}</Dialog.Title>
		<form onsubmit={save} class="grid gap-4" aria-busy={saving}>
			<Field.Field>
				<Field.Label for="date" required>
					{filing ? m.declaration_filing_date() : refund ? m.ca3_received() : m.declaration_debit()}
				</Field.Label>
				<Input type="date" id="date" name="date" required />
			</Field.Field>
			{#if filing && calculation}
				<h3 class="font-semibold">{m.declaration_figures()}</h3>
				<div class="grid gap-3 sm:grid-cols-2">
					{#each order as field (field)}
						{@render amount(
							field,
							field + ' · ' + boxes[field](),
							calculation.fields.find((item) => item.field === field)?.amount
						)}
					{/each}
				</div>
				{@render amount('amount', m.ca3_amount(), calculation.estimate.balance ?? '')}
				<p class="text-muted-foreground">{m.ca3_negative()}</p>
			{:else if filing}
				<h3 class="font-semibold">{m.urssaf_declared()}</h3>
				<div class="grid gap-3 sm:grid-cols-3">
					{#each categories as category (category.field)}
						{@render amount(
							category.field,
							category.label(),
							lines.urssaf?.find((item) => item.category === category.field)?.net ?? '0'
						)}
					{/each}
				</div>
				{@render amount('amount', m.declaration_due(), '')}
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
			<Dialog.Footer><Button type="submit" disabled={saving}>{title}</Button></Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
