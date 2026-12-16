<script lang="ts">
	import Hint from '#lib/components/Hint.svelte';
	import { Label } from '#lib/components/ui/label/index.js';
	import { cn } from '#lib/utils.js';
	import type { ComponentProps } from 'svelte';

	let {
		ref = $bindable(null),
		class: className,
		children,
		required = false,
		hint,
		...restProps
	}: ComponentProps<typeof Label> & {
		required?: boolean;
		/** Explains the field in a tooltip, on an info icon next to the label. */
		hint?: string;
	} = $props();
</script>

{#snippet label()}
	<Label
		bind:ref
		data-slot="field-label"
		class={cn(
			'group/field-label peer/field-label flex w-fit gap-2 leading-snug group-data-[disabled=true]/field:opacity-50 has-data-checked:border-primary/30 has-data-checked:bg-primary/5 has-[>[data-slot=field]]:rounded-md has-[>[data-slot=field]]:border has-[>[data-slot=field]]:not-has-[:disabled,[data-disabled]]:hover:bg-muted/50 has-[>[data-slot=field]]:has-[:focus-visible]:border-ring has-[>[data-slot=field]]:has-[:focus-visible]:ring-3 has-[>[data-slot=field]]:has-[:focus-visible]:ring-ring/50 *:data-[slot=field]:p-3 dark:has-data-checked:border-primary/20 dark:has-data-checked:bg-primary/10',
			'has-[>[data-slot=field]]:w-full has-[>[data-slot=field]]:flex-col',
			className
		)}
		{...restProps}
	>
		{@render children?.()}
		{#if required}<span class="-ml-1.5 text-destructive" aria-hidden="true">*</span>{/if}
	</Label>
{/snippet}

<!-- The hint's icon stays outside the label, so the field's accessible name is the label's text alone. -->
{#if hint}
	<div class="flex items-center gap-1.5">
		{@render label()}
		<Hint {hint} />
	</div>
{:else}
	{@render label()}
{/if}
