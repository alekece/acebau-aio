<script lang="ts">
	import ContactInput from '#lib/components/ContactInput.svelte';
	import UrlInput from '#lib/components/UrlInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { SupplierForm } from './suppliers.js';

	let {
		supplier = $bindable(),
		wide = false,
		invalid = $bindable(false)
	}: {
		supplier: SupplierForm;
		/** Puts four fields on a line on a large screen. */
		wide?: boolean;
		invalid?: boolean;
	} = $props();

	let emailInvalid = $state(false);
	let phoneInvalid = $state(false);

	$effect(() => {
		invalid = emailInvalid || phoneInvalid;
	});
</script>

{#snippet name()}
	<Field.Field>
		<Field.Label for="supplier-name" required>{m.supplier_name()}</Field.Label>
		<Input id="supplier-name" required bind:value={supplier.name} />
	</Field.Field>
{/snippet}

{#snippet site()}
	<Field.Field>
		<Field.Label for="supplier-site">{m.supplier_site()}</Field.Label>
		<UrlInput id="supplier-site" bind:value={supplier.website} />
	</Field.Field>
{/snippet}

{#snippet email()}
	<Field.Field>
		<Field.Label for="supplier-email">{m.supplier_email()}</Field.Label>
		<ContactInput
			id="supplier-email"
			kind="email"
			bind:value={supplier.email}
			bind:invalid={emailInvalid}
		/>
	</Field.Field>
{/snippet}

{#snippet phone()}
	<Field.Field>
		<Field.Label for="supplier-phone">{m.supplier_phone()}</Field.Label>
		<ContactInput
			id="supplier-phone"
			kind="phone"
			bind:value={supplier.phone}
			bind:invalid={phoneInvalid}
		/>
	</Field.Field>
{/snippet}

{#snippet note()}
	<Field.Field class="col-span-full">
		<Field.Label for="supplier-note">{m.note()}</Field.Label>
		<Input id="supplier-note" bind:value={supplier.note} />
	</Field.Field>
{/snippet}

<!-- On a page, short fields share lines: two to a line, four on a large screen. -->
<div
	class="grid items-start gap-4 {wide
		? 'sm:grid-cols-2 xl:grid-cols-[1fr_1.2fr_1.15fr_0.85fr]'
		: ''}"
>
	{@render name()}
	{@render site()}
	{@render email()}
	{@render phone()}
	{@render note()}
</div>
