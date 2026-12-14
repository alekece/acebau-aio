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
		/** Marks the value as wrong. */
		invalid?: boolean;
		class?: string;
	} = $props();
</script>

<!-- A calculated value shown among fields: shaped like one, but shaded and inert, so nobody tries to type in it.
	The read-only textbox role is what lets it be marked invalid; <output> stays so a label can name it. -->
<!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
<output
	{id}
	role="textbox"
	aria-readonly="true"
	aria-invalid={invalid || undefined}
	class={cn(
		'flex h-9 w-full min-w-0 items-center truncate rounded-md border border-transparent bg-muted px-2.5 text-base text-foreground tabular-nums select-text aria-invalid:border-destructive md:text-sm',
		className
	)}
>
	{value}
</output>
