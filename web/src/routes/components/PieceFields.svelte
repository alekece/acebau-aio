<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { Piece } from './example.svelte.js';

	let {
		piece = $bindable(),
		creating = false
	}: {
		piece: Piece;
		/** Asks for the 3MF file of the first version, which only a new piece needs. */
		creating?: boolean;
	} = $props();
</script>

<Field.Field>
	<HintedLabel
		for="piece-reference"
		required
		label={m.piece_reference()}
		hint={m.piece_reference_hint()}
	/>
	<Input id="piece-reference" class="font-mono" required bind:value={piece.reference} />
</Field.Field>
{#if creating}
	<Field.Field>
		<HintedLabel for="piece-file" required label={m.piece_file()} hint={m.piece_file_hint()} />
		<Input id="piece-file" type="file" accept=".3mf" required />
	</Field.Field>
{/if}
<Field.Field>
	<Field.Label for="piece-description">{m.description()}</Field.Label>
	<Textarea id="piece-description" bind:value={piece.description} />
</Field.Field>
