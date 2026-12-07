<script lang="ts">
	import StarIcon from '@lucide/svelte/icons/star';

	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The most stars a rating can have. */
	const MAXIMUM = 5;

	let {
		id,
		value = $bindable(0),
		editable = false
	}: {
		id?: string;
		value?: number;
		/** Lets a click on a star set the rating. */
		editable?: boolean;
	} = $props();

	function starClass(index: number) {
		return index < value ? 'fill-primary text-primary' : 'text-muted-foreground/40';
	}
</script>

{#if editable}
	<div {id} class="flex gap-0.5" role="radiogroup" aria-label={m.profile_quality()}>
		{#each { length: MAXIMUM }, index (index)}
			<Button
				variant="ghost"
				size="icon-sm"
				role="radio"
				aria-checked={index + 1 === value}
				aria-label={m.quality_rating({ value: index + 1, maximum: MAXIMUM })}
				onclick={() => (value = index + 1)}
			>
				<StarIcon class="size-5 {starClass(index)}" />
			</Button>
		{/each}
	</div>
{:else}
	<span
		class="inline-flex gap-0.5"
		role="img"
		aria-label={m.quality_rating({ value, maximum: MAXIMUM })}
	>
		{#each { length: MAXIMUM }, index (index)}
			<StarIcon class="size-3.5 {starClass(index)}" />
		{/each}
	</span>
{/if}
