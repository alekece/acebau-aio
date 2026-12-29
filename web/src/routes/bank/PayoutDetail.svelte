<script lang="ts">
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../accounting/book.js';
	import type { Movement } from './bank.js';

	let { row, onchange }: { row: Movement; onchange: () => void | Promise<void> } = $props();
	let open = $state(false);
	let saving = $state(false);
	let error = $state('');

	async function detach() {
		saving = true;
		error = '';
		try {
			await ApiError.unwrap(
				api.DELETE('/api/bank-movements/{movement_id}/payout', {
					params: { path: { movement_id: row.id } }
				})
			);
			open = false;
			await onchange();
		} catch (reason) {
			error = ApiError.message(reason);
		} finally {
			saving = false;
		}
	}
</script>

<Dialog.Root
	{open}
	onOpenChange={(value: boolean) => {
		if (!saving) open = value;
	}}
>
	<Dialog.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="link" class="h-auto p-0 text-xs">
				{m.payout_order()}
				{row.payout_order}
			</Button>
		{/snippet}
	</Dialog.Trigger>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.payout_order()} {row.payout_order}</Dialog.Title>
			<Dialog.Description>
				Shopify Payments · {row.payout_id} · {bookDate(row.payout_date!)}
			</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body class="space-y-3">
			<dl class="grid grid-cols-3 gap-2 tabular-nums">
				<div>
					<dt class="text-sm text-muted-foreground">{m.payout_gross()}</dt>
					<dd>{money(row.payout_gross!)}</dd>
				</div>
				<div>
					<dt class="text-sm text-muted-foreground">{m.payout_fee()}</dt>
					<dd>{money(row.payout_fee!)}</dd>
				</div>
				<div>
					<dt class="text-sm text-muted-foreground">{m.payout_net()}</dt>
					<dd>{money(row.amount)}</dd>
				</div>
			</dl>
			{#if row.classification !== 'unclassified'}<p class="text-sm text-muted-foreground">
					{m.payout_reconciled()}
				</p>{/if}
			{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" disabled={saving} onclick={() => (open = false)}>
				{m.close()}
			</Button>
			{#if row.classification === 'unclassified'}
				<Button variant="destructive" disabled={saving} onclick={detach}>
					{m.payout_detach()}
				</Button>
			{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
