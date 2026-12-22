<script lang="ts">
	import StarIcon from '@lucide/svelte/icons/star';

	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.js';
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

	let preview = $state<number>();

	function starClass(index: number) {
		return index < (preview ?? value) ? 'fill-warning text-warning' : 'text-muted-foreground/40';
	}
</script>

{#if editable}
	<!-- Hovering or moving between stars previews the rating without saving it. -->
	<ToggleGroup.Root
		{id}
		type="single"
		onpointerleave={() => (preview = undefined)}
		aria-label={m.profile_quality()}
		bind:value={() => String(value), (chosen) => chosen && (value = Number(chosen))}
	>
		{#each { length: MAXIMUM }, index (index)}
			<ToggleGroup.Item
				value={String(index + 1)}
				class="w-6 min-w-6 group-data-[spacing=0]/toggle-group:px-0 hover:bg-transparent aria-pressed:bg-transparent data-[state=on]:bg-transparent"
				onpointerenter={() => (preview = index + 1)}
				onfocus={(event: FocusEvent) => {
					if (
						event.currentTarget instanceof Element &&
						event.currentTarget.matches(':focus-visible')
					)
						preview = index + 1;
				}}
				onblur={() => (preview = undefined)}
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
