<script lang="ts">
	/** The colour of the material itself, stored with it, not a colour of the interface. */
	let { color }: { color: string } = $props();
</script>

<span
	class="inline-block size-3 shrink-0 rounded-full border border-border"
	style:background-color={color}
	aria-hidden="true"
></span>
