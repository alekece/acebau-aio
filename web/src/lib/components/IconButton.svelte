<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAnchorAttributes, HTMLButtonAttributes } from 'svelte/elements';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';

	/** How long the pointer rests on the button before its label appears. */
	const TOOLTIP_DELAY = 600;

	type Props = {
		/** What the button does, read by screen readers and shown on hover. */
		label: string;
		/** A removal turns red on hover or keyboard focus. A confirmation is green. */
		tone?: 'neutral' | 'destructive' | 'success';
		class?: string;
		children: Snippet;
	} & Omit<HTMLButtonAttributes & HTMLAnchorAttributes, 'class' | 'children'>;

	let { label, tone = 'neutral', class: className = '', children, ...rest }: Props = $props();

	const colors = {
		neutral: 'text-muted-foreground hover:text-foreground',
		destructive:
			'text-muted-foreground hover:bg-destructive/10 hover:text-destructive focus-visible:bg-destructive/10 focus-visible:text-destructive',
		success: 'text-success hover:bg-success/10 hover:text-success'
	};
</script>

<!-- Every button showing only an icon says what it does when the pointer rests on it. -->
<Tooltip.Provider delayDuration={TOOLTIP_DELAY}>
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}
				<Button
					{...props}
					{...rest}
					variant="ghost"
					size="icon-sm"
					class="{colors[tone]} {className}"
					aria-label={label}
				>
					{@render children()}
				</Button>
			{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Content>{label}</Tooltip.Content>
	</Tooltip.Root>
</Tooltip.Provider>
