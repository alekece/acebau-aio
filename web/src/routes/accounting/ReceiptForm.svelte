<script lang="ts">
	import ReceiptFields from './ReceiptFields.svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { type Receipt, type RecordRow } from './receipts.js';

	let {
		row,
		onclose,
		onsaved
	}: { row?: RecordRow; onclose: () => void; onsaved: (row: RecordRow) => void } = $props();
	let form: { receipt: () => Receipt };
	let reason = $state('');
	let saving = $state(false);
	let error = $state('');
	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		saving = true;
		error = '';
		const receipt = form.receipt();
		try {
			const result = row
				? await ApiError.unwrap(
						api.POST('/api/receipts/{receipt_id}/corrections', {
							params: { path: { receipt_id: row.id } },
							body: { receipt, reason }
						})
					)
				: await ApiError.unwrap(api.POST('/api/receipts', { body: receipt }));
			onsaved(result);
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
		<Dialog.Header>
			<Dialog.Title>{row ? m.receipt_correct() : m.receipt_add()}</Dialog.Title>
		</Dialog.Header>
		<form class="grid gap-4" onsubmit={save}>
			<ReceiptFields bind:this={form} {row} />
			{#if row}<Field.Field>
					<Field.Label for="reason" required>{m.receipt_reason()}</Field.Label><Input
						id="reason"
						required
						bind:value={reason}
					/>
				</Field.Field>{/if}
			{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			<Dialog.Footer>
				<Button variant="outline" type="button" disabled={saving} onclick={onclose}>
					{m.cancel()}
				</Button>
				<Button type="submit" disabled={saving}>{m.save()}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
