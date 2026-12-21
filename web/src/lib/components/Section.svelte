<script lang="ts">
	import type { Snippet } from 'svelte';

	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import { m } from '#lib/paraglide/messages.js';

	let {
		id,
		title,
		padded = false,
		collapsible = false,
		framed = true,
		class: className = '',
		actions,
		children
	}: {
		/** Lets a link lead straight to the section. */
		id?: string;
		title: string;
		/** Spaces fields from the frame; a table fills it edge to edge. */
		padded?: boolean;
		/** Lets a long section fold away, so the rest of the page is closer; short ones always stay open. */
		collapsible?: boolean;
		/** Draws the frame around the content; content that is a frame itself, such as a drop zone, goes without. */
		framed?: boolean;
		/** Places the section in a grid of cards, such as the columns it spans. */
		class?: string;
		/** The search and buttons acting on the content, at the right of the title. */
		actions?: Snippet;
		children: Snippet;
	} = $props();

	let open = $state(true);
</script>

<!-- A part of a page: its title and actions, then its content in a frame, which a long section can fold away.
     Its frame fills the height it is given, so cards side by side line up. -->
<section {id} class="flex flex-col gap-3 {className}">
	<div class="flex min-h-9 flex-wrap items-center justify-between gap-2">
		<div class="flex items-center gap-1 {collapsible ? '-ml-2' : ''}">
			{#if collapsible}<ExpandButton bind:open label={m.section_toggle({ title })} />{/if}
			<h2 class="text-sm font-medium">{title}</h2>
		</div>
		{#if actions && open}
			<div class="flex flex-wrap items-center gap-2">{@render actions()}</div>
		{/if}
	</div>
	{#if open}
		<div class="flex flex-1 flex-col {framed ? 'rounded-lg border' : ''} {padded ? 'p-4' : ''}">
			{@render children()}
		</div>
	{/if}
</section>
