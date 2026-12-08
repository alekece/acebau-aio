<script lang="ts">
	let {
		accept,
		label,
		onfile,
		input = $bindable(null)
	}: {
		/** The kinds of file it takes, as a file input accepts them. */
		accept?: string;
		/** What the file is for, read by screen readers. */
		label: string;
		onfile: (file: File) => void;
		/** The hidden input, whose click opens the file system's picker from a button standing for the file. */
		input?: HTMLInputElement | null;
	} = $props();

	function take(event: Event & { currentTarget: HTMLInputElement }) {
		const file = event.currentTarget.files?.[0];

		// Picking the same file again must still count as a change.
		event.currentTarget.value = '';
		if (file) onfile(file);
	}
</script>

<!-- The input stays hidden: something visible, such as a replace button, opens it. -->
<input
	bind:this={input}
	type="file"
	{accept}
	class="sr-only"
	tabindex="-1"
	aria-label={label}
	onchange={take}
/>
