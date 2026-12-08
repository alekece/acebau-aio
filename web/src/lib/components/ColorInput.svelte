<script lang="ts">
	import { Input } from '#lib/components/ui/input/index.js';

	let {
		value = $bindable(),
		id,
		label,
		class: className = ''
	}: {
		/** The colour as `rgb(r g b)`, as colours of materials and options are stored. */
		value: string;
		id?: string;
		label: string;
		class?: string;
	} = $props();

	const channels = (color: string) => color.match(/\d+/g)?.slice(0, 3).map(Number) ?? [0, 0, 0];

	// The browser's colour picker reads and writes the hexadecimal form.
	const hexadecimal = $derived(
		`#${channels(value)
			.map((channel) => channel.toString(16).padStart(2, '0'))
			.join('')}`
	);

	function pick(hex: string) {
		const [red, green, blue] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

		value = `rgb(${red} ${green} ${blue})`;
	}
</script>

<Input
	{id}
	type="color"
	class="w-12 shrink-0 cursor-pointer p-1 {className}"
	aria-label={label}
	bind:value={() => hexadecimal, pick}
/>
