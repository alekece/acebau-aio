<script lang="ts">
	import StarIcon from '@lucide/svelte/icons/star';

	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** The most stars a rating can have. */
	const MAXIMUM = 5;

	let {
		id,
		value = $bindable(0),
		editable = false,
		required = false
	}: {
		id?: string;
		value?: number;
		/** Lets a click on a star set the rating. */
		editable?: boolean;
		required?: boolean;
	} = $props();

	function starClass(index: number) {
		return index < value ? 'fill-primary text-primary' : 'text-muted-foreground/40';
	}
</script>

{#if editable}
	<!-- Bordered like the other fields: each star is a choice, and the stars up to the chosen one light up. -->
	<ToggleGroup.Root
		{id}
		type="single"
		variant="outline"
		class="w-full"
		aria-label={m.profile_quality()}
		aria-required={required}
		bind:value={() => String(value), (chosen) => chosen && (value = Number(chosen))}
	>
		{#each { length: MAXIMUM }, index (index)}
			<ToggleGroup.Item
				value={String(index + 1)}
				class="flex-1 data-[state=on]:bg-transparent"
				aria-label={m.quality_rating({ value: index + 1, maximum: MAXIMUM })}
			>
				<StarIcon class={starClass(index)} />
			</ToggleGroup.Item>
		{/each}
	</ToggleGroup.Root>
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
