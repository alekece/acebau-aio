<script lang="ts">
	import PageHeader from '#lib/components/PageHeader.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import Invoices from './Invoices.svelte';
</script>

<svelte:head><title>{m.invoices()} · {m.app_name()}</title></svelte:head>
<PageHeader><h1 class="truncate text-sm font-medium">{m.invoices()}</h1></PageHeader>
<div class="p-4 md:p-6"><Invoices /></div>
