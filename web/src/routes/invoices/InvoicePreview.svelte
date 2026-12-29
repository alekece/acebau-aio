<script lang="ts">
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import Original from '../accounting/Original.svelte';
	import type { Invoice } from './invoices.js';
	let { invoice, onclose }: { invoice: Invoice; onclose: () => void } = $props();
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open) onclose();
	}}
>
	<Dialog.Content
		class="sm:max-w-5xl print:inset-0 print:max-w-none print:translate-0 print:p-0 print:ring-0"
		aria-describedby={undefined}
	>
		<Dialog.Header class="print:hidden">
			<Dialog.Title>{m.invoice_view({ reference: invoice.issued.reference })}</Dialog.Title>
		</Dialog.Header>
		<div class="grid min-w-0 gap-4">
			<Original id={invoice.original_ids[0]} title={invoice.issued.reference} controls />
		</div>
	</Dialog.Content>
</Dialog.Root>
