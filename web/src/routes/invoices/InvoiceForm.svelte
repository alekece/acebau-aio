<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { amounts, fields } from '../accounting/receipts.js';
	import { headings, type Invoice } from './invoices.js';

	let { invoices, onclose }: { invoices: Invoice[]; onclose: () => void } = $props();
	const information = [
		'source',
		'reference',
		'customer',
		'activity',
		'issue_date',
		'due_date'
	] as const;
	function emptyLine() {
		return { description: '', net: '', vat: '' };
	}
	let issued = $state<Invoice['issued']>({
		source: '',
		reference: '',
		customer: '',
		activity: '',
		issue_date: '',
		due_date: '',
		net: '',
		vat: '',
		gross: '',
		lines: [emptyLine()]
	});
	let saving = $state(false);
	let error = $state('');
	const duplicate = $derived(
		invoices.find(
			({ issued: other }) =>
				other.source === issued.source.trim() && other.reference === issued.reference.trim()
		)
	);

	function amountStrings(line: Pick<Invoice['issued'], 'net' | 'vat'>) {
		return { net: line.net.replace(',', '.'), vat: line.vat.replace(',', '.') };
	}
	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving || duplicate) return;
		saving = true;
		error = '';
		try {
			const invoice = await ApiError.unwrap(
				api.POST('/api/invoices', {
					body: {
						...issued,
						...amountStrings(issued),
						gross: issued.gross.replace(',', '.'),
						lines: issued.lines.map((line) => ({ ...line, ...amountStrings(line) }))
					}
				})
			);
			await goto(resolve('/invoices/[id]', { id: String(invoice.id) }));
		} catch (e) {
			error = ApiError.message(e);
			saving = false;
		}
	}
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !saving) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Header><Dialog.Title>{m.invoice_add()}</Dialog.Title></Dialog.Header>
		<form class="grid min-w-0 gap-4" onsubmit={save}>
			<div class="grid gap-3 sm:grid-cols-2">
				{#each information as key (key)}
					<Field.Field>
						<Field.Label for={key} required>{headings[key]()}</Field.Label>
						<Input
							id={key}
							type={key.endsWith('_date') ? 'date' : 'text'}
							required
							bind:value={issued[key]}
						/>
					</Field.Field>
				{/each}
			</div>
			{#if duplicate}
				<p role="alert">
					{m.invoice_duplicate()}
					<Button variant="link" href={resolve('/invoices/[id]', { id: String(duplicate.id) })}>
						{duplicate.issued.reference} · {duplicate.issued.customer}
					</Button>
				</p>
			{/if}
			<div class="space-y-3 border-y py-4">
				<h3 class="font-semibold">{m.receipt_lines()}</h3>
				{#each issued.lines as line, i (line)}
					<div
						class="grid grid-cols-[1fr_1fr_auto] items-end gap-2 sm:grid-cols-[2fr_1fr_1fr_auto]"
					>
						<Field.Field class="col-span-3 sm:col-span-1">
							<Field.Label for={'line-' + i} required>{m.receipt_description()}</Field.Label>
							<Input id={'line-' + i} required bind:value={line.description} />
						</Field.Field>
						{#each ['net', 'vat'] as const as key (key)}
							<Field.Field>
								<Field.Label for={key + i} required>{fields[key]()}</Field.Label>
								<Input id={key + i} inputmode="decimal" required bind:value={line[key]} />
							</Field.Field>
						{/each}
						<IconButton
							tone="destructive"
							class="size-9"
							label={m.invoice_remove({ number: i + 1 })}
							disabled={issued.lines.length === 1}
							onclick={() => issued.lines.splice(i, 1)}
						>
							<TrashIcon />
						</IconButton>
					</div>
				{/each}
				<Button type="button" variant="outline" onclick={() => issued.lines.push(emptyLine())}>
					<PlusIcon />{m.invoice_line()}
				</Button>
			</div>
			<div class="grid grid-cols-3 gap-3">
				{#each amounts as key (key)}
					<Field.Field>
						<Field.Label for={key} required>{fields[key]()} (€)</Field.Label>
						<Input id={key} inputmode="decimal" required bind:value={issued[key]} />
					</Field.Field>
				{/each}
			</div>
			{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			<Dialog.Footer>
				<Button type="button" variant="outline" disabled={saving} onclick={onclose}>
					{m.cancel()}
				</Button><Button type="submit" disabled={saving || !!duplicate}>{m.save()}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
