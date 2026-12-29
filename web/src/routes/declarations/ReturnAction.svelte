<script lang="ts">
	import FileCheckIcon from '@lucide/svelte/icons/file-check';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import CheckIcon from '@lucide/svelte/icons/check';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import IconButton from '#lib/components/IconButton.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { shown, type Declaration } from './declarations.js';

	let {
		row,
		onaction,
		disabled
	}: { row: Declaration; onaction: (row: Declaration) => void; disabled?: boolean } = $props();
	const filing = $derived(row.status === 'preparing');
	const attach = $derived(filing && !row.filing_receipt_ids.length);
	const payment = $derived(row.status === 'payment_due');
	const description = $derived(shown(row, 'authority') + ' ' + shown(row, 'period'));
	const label = $derived(
		filing
			? (attach ? m.declaration_attach() : m.declaration_file()) + ' · ' + description
			: payment
				? m.declaration_pay() + ' · ' + description
				: m.declaration_detail({ label: description })
	);
</script>

<IconButton
	{label}
	{disabled}
	onclick={() => onaction(row)}
	class={payment ? 'hover:bg-success/10 hover:text-success focus-visible:text-success' : ''}
>
	{#if attach}<PaperclipIcon />{:else if filing}<FileCheckIcon />{:else if payment}<CheckIcon
		/>{:else}<EyeIcon />{/if}
</IconButton>
