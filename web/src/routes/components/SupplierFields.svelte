<script lang="ts">
	import ContactInput from '#lib/components/ContactInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { Supplier } from './example.svelte.js';

	let {
		supplier = $bindable(),
		wide = false
	}: {
		supplier: Supplier;
		/** Puts the short fields side by side, on a page rather than a dialog. */
		wide?: boolean;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 {wide ? 'sm:grid-cols-2' : ''}">
	<Field.Field>
		<Field.Label for="supplier-name" required>{m.supplier_name()}</Field.Label>
		<Input id="supplier-name" required bind:value={supplier.name} />
	</Field.Field>
	<Field.Field>
		<Field.Label for="supplier-site">{m.supplier_site()}</Field.Label>
		<Input id="supplier-site" type="url" bind:value={supplier.site} />
	</Field.Field>
	<Field.Field>
		<Field.Label for="supplier-email">{m.supplier_email()}</Field.Label>
		<ContactInput id="supplier-email" kind="email" bind:value={supplier.email} />
	</Field.Field>
	<Field.Field>
		<Field.Label for="supplier-phone">{m.supplier_phone()}</Field.Label>
		<ContactInput id="supplier-phone" kind="phone" bind:value={supplier.phone} />
	</Field.Field>
	<Field.Field class={wide ? 'sm:col-span-2' : ''}>
		<Field.Label for="supplier-note">{m.supplier_note()}</Field.Label>
		<Textarea id="supplier-note" bind:value={supplier.note} />
	</Field.Field>
</div>
