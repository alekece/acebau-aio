<script lang="ts">
	import { cn } from '#lib/utils.js';

	let {
		color,
		class: className = ''
	}: {
		/** A colour stored with the data, such as a filament's shade; without it, a theme class colours the dot. */
		color?: string;
		class?: string;
	} = $props();
</script>

<span
	class={cn('inline-block size-3 shrink-0 rounded-full border border-border', className)}
	style:background-color={color}
	aria-hidden="true"
></span>
