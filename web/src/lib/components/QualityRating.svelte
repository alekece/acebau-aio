<script lang="ts">
	import StarIcon from '@lucide/svelte/icons/star';

	import { m } from '#lib/paraglide/messages.js';

	/** The most stars a rating can have. */
	const MAXIMUM = 5;

	let { value }: { value: number } = $props();
</script>

<span
	class="inline-flex gap-0.5"
	role="img"
	aria-label={m.quality_rating({ value, maximum: MAXIMUM })}
>
	{#each { length: MAXIMUM }, index (index)}
		<StarIcon
			class={index < value
				? 'size-3.5 fill-primary text-primary'
				: 'size-3.5 text-muted-foreground/40'}
		/>
	{/each}
</span>
