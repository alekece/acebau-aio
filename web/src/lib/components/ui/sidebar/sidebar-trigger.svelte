<script lang="ts">
	import PanelLeftIcon from '@lucide/svelte/icons/panel-left';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { cn } from '#lib/utils.js';
	import { useSidebar } from './context.svelte.js';
	import type { ComponentProps } from 'svelte';

	let {
		ref = $bindable(null),
		class: className,
		onclick,
		...restProps
	}: ComponentProps<typeof Button> & {
		onclick?: (e: MouseEvent) => void;
	} = $props();

	const sidebar = useSidebar();
</script>

<!-- Like every icon button of the app, it says what it does when the pointer rests on it. -->
<Tooltip.Provider delayDuration={600}>
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<Button
					{...props}
					bind:ref
					data-sidebar="trigger"
					data-slot="sidebar-trigger"
					variant="ghost"
					size="icon-sm"
					class={cn(className)}
					type="button"
					onclick={(e) => {
						onclick?.(e);
						sidebar.toggle();
					}}
					{...restProps}
				>
					<PanelLeftIcon class="cn-rtl-flip" />
				</Button>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>{restProps['aria-label']}</Tooltip.Content>
	</Tooltip.Root>
</Tooltip.Provider>
