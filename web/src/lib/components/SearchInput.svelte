<script lang="ts">
	import SearchIcon from '@lucide/svelte/icons/search';

	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let { value = $bindable('') }: { value?: string } = $props();
</script>

<InputGroup.Root class="w-64">
	<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
	<InputGroup.Input type="search" placeholder={m.search()} aria-label={m.search()} bind:value />
</InputGroup.Root>
