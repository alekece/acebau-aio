<script lang="ts">
	import FileDrop from '#lib/components/FileDrop.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { PieceForm } from './pieces.js';

	let {
		wide = false,
		piece = $bindable(),
		creating = false,
		fill = false,
		onfile
	}: {
		/** Puts the short fields side by side. */
		wide?: boolean;
		piece: PieceForm;
		/** Offers to choose the 3MF file of the first version, which can also come later. */
		creating?: boolean;
		/** Lets the description grow to the height of its card. */
		fill?: boolean;
		/** Receives the file chosen for the first version. */
		onfile?: (file: File) => void;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div
	class="grid items-start gap-4 {wide ? 'lg:grid-cols-3' : ''} {fill
		? 'flex-1 grid-rows-[auto_1fr]'
		: ''}"
>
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
			<HintedLabel for="piece-file" label={m.piece_file()} hint={m.piece_file_hint()} />
			<FileDrop
				id="piece-file"
				accept=".3mf"
				label={m.file_drop()}
				hint={m.file_formats_3mf()}
				{onfile}
			/>
		</Field.Field>
	{/if}
	<Field.Field class="{wide ? 'lg:col-span-3' : ''} {fill ? 'h-full' : ''}">
		<Field.Label for="piece-description">{m.description()}</Field.Label>
		<Textarea
			id="piece-description"
			class={fill ? 'flex-1 resize-none' : ''}
			bind:value={piece.description}
		/>
	</Field.Field>
</div>
