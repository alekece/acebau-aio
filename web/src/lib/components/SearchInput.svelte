<script lang="ts">
	import SearchIcon from '@lucide/svelte/icons/search';
	import XIcon from '@lucide/svelte/icons/x';

	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let { value = $bindable('') }: { value?: string } = $props();
</script>

<InputGroup.Root class="w-64">
	<InputGroup.Addon><SearchIcon /></InputGroup.Addon>
	<!-- The browser's own clear button is hidden for one that matches the other icons. -->
	<InputGroup.Input
		type="search"
		class="[&::-webkit-search-cancel-button]:appearance-none"
		placeholder={m.search()}
		aria-label={m.search()}
		bind:value
	/>
	{#if value}
		<InputGroup.Addon align="inline-end">
			<Tooltip.Provider delayDuration={600}>
				<Tooltip.Root>
					<Tooltip.Trigger>
						{#snippet child({ props })}
							<InputGroup.Button
								{...props}
								size="icon-xs"
								aria-label={m.search_clear()}
								onclick={() => (value = '')}
							>
								<XIcon />
							</InputGroup.Button>
						{/snippet}
					</Tooltip.Trigger>
					<Tooltip.Content>{m.search_clear()}</Tooltip.Content>
				</Tooltip.Root>
			</Tooltip.Provider>
		</InputGroup.Addon>
	{/if}
</InputGroup.Root>
