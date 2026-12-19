<script lang="ts">
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { PieceForm } from './pieces.js';

	let {
		wide = false,
		piece = $bindable(),
		fill = false
	}: {
		/** Puts the short fields side by side. */
		wide?: boolean;
		piece: PieceForm;
		/** Lets the description grow to the height of its card. */
		fill?: boolean;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div
	class="grid items-start gap-4 {wide ? 'lg:grid-cols-3' : ''} {fill
		? 'flex-1 grid-rows-[auto_1fr]'
		: ''}"
>
	<Field.Field>
		<Field.Label for="piece-reference" required hint={m.piece_reference_hint()}>
			{m.piece_reference()}
		</Field.Label>
		<Input id="piece-reference" class="font-mono" required bind:value={piece.reference} />
	</Field.Field>
	<Field.Field class="{wide ? 'lg:col-span-3' : ''} {fill ? 'h-full' : ''}">
		<Field.Label for="piece-description">{m.description()}</Field.Label>
		<Textarea
			id="piece-description"
			class={fill ? 'flex-1 resize-none' : ''}
			bind:value={piece.description}
		/>
	</Field.Field>
</div>
