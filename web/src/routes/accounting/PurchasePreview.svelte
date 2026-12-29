<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import Original from './Original.svelte';
	import type { PurchaseRow } from './purchases.js';
	let { row, onclose }: { row: PurchaseRow; onclose: () => void } = $props();
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-4xl">
		<Dialog.Header>
			<Dialog.Title>{m.purchase_evidence()} · {row.payment.supplier}</Dialog.Title>
		</Dialog.Header>
		<Dialog.Body class="space-y-4">
			<Original id={row.evidence_ids[0]} title={row.payment.supplier} controls />
		</Dialog.Body>
	</Dialog.Content>
</Dialog.Root>
