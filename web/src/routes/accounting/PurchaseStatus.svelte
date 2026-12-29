<script lang="ts">
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { statuses, type PurchaseRow } from './purchases.js';
	let { row }: { row: PurchaseRow } = $props();
	const status = $derived(row.payment.vat_status);
</script>

{#if row.claimed_month}
	<Badge class="rounded-md text-xs" variant="success">{m.purchase_claimed()}</Badge>
{:else if !row.evidence_ids.length}
	<Badge class="rounded-md text-xs" variant="warning">{m.purchase_unverified()}</Badge>
{:else}
	<Badge
		class="rounded-md text-xs"
		variant={status === 'pending' ? 'warning' : status === 'retained' ? 'info' : 'muted'}
	>
		{statuses[status]()}
	</Badge>
{/if}
