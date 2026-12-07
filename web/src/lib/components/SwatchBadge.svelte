<script lang="ts">
	import type { Attachment } from 'svelte/attachments';

	import { Badge } from '#lib/components/ui/badge/index.js';

	let { color, label }: { color: string; label: string } = $props();

	let dark = $state(false);

	/** Relative luminance of an sRGB channel, as WCAG defines it. */
	function linear(channel: number) {
		const value = channel / 255;

		return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
	}

	// Reads the colour as the browser resolved it and keeps the text that contrasts most with it.
	const measure: Attachment<HTMLElement> = (element) => {
		void color;

		const [red = 0, green = 0, blue = 0] =
			getComputedStyle(element)
				.backgroundColor.match(/[\d.]+/g)
				?.map(Number) ?? [];
		const luminance = 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);

		dark = (luminance + 0.05) / 0.05 > 1.05 / (luminance + 0.05);
	};
</script>

<!-- The border is the colour nudged towards the text's ink: darker on a light colour, lighter on a dark one. -->
<span {@attach measure} style:background-color={color} class="inline-flex rounded-4xl">
	<Badge
		class="bg-transparent {dark ? 'text-swatch-ink-dark' : 'text-swatch-ink-light'}"
		style="border-color: color-mix(in oklab, {color}, var(--swatch-ink-{dark
			? 'dark'
			: 'light'}) 30%)"
	>
		{label}
	</Badge>
</span>
