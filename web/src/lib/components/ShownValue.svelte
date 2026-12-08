<script lang="ts">
	import { cn } from '#lib/utils.js';

	let {
		id,
		value,
		invalid = false,
		class: className = ''
	}: {
		/** Lets a field label name it, as for an input. */
		id: string;
		value: string;
		/** Marks the value as wrong, such as a SKU another variant has. */
		invalid?: boolean;
		class?: string;
	} = $props();
</script>

<!-- A calculated value shown among fields: shaped like one, but shaded and inert, so nobody tries to type in it. -->
<output
	{id}
	aria-invalid={invalid || undefined}
	class={cn(
		'flex h-9 w-full min-w-0 items-center truncate rounded-md border border-transparent bg-muted px-2.5 text-base text-foreground tabular-nums select-text aria-invalid:border-destructive md:text-sm',
		className
	)}
>
	{value}
</output>
