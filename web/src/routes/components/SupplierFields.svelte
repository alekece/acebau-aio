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
		/** Lays the fields out for a page: the short ones stacked beside the note. */
		wide?: boolean;
	} = $props();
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
		<Input id="supplier-site" type="url" bind:value={supplier.site} />
	</Field.Field>
{/snippet}

{#snippet email()}
	<Field.Field>
		<Field.Label for="supplier-email">{m.supplier_email()}</Field.Label>
		<ContactInput id="supplier-email" kind="email" bind:value={supplier.email} />
	</Field.Field>
{/snippet}

{#snippet phone()}
	<Field.Field>
		<Field.Label for="supplier-phone">{m.supplier_phone()}</Field.Label>
		<ContactInput id="supplier-phone" kind="phone" bind:value={supplier.phone} />
	</Field.Field>
{/snippet}

{#snippet note(fill: boolean)}
	<Field.Field class={fill ? 'flex-1' : ''}>
		<Field.Label for="supplier-note">{m.supplier_note()}</Field.Label>
		<Textarea
			id="supplier-note"
			class={fill ? 'min-h-24 flex-1 resize-none' : ''}
			bind:value={supplier.note}
		/>
	</Field.Field>
{/snippet}

<!-- On a page, the short fields stack beside the note, which fills their height; in a dialog they share
     lines above it. -->
{#if wide}
	<div class="grid gap-4 lg:grid-cols-3">
		<div class="flex flex-col gap-4">
			{@render name()}
			{@render site()}
			{@render email()}
			{@render phone()}
		</div>
		<div class="flex lg:col-span-2">{@render note(true)}</div>
	</div>
{:else}
	<div class="grid items-start gap-4">
		{@render name()}
		{@render site()}
		{@render email()}
		{@render phone()}
		<div class="">{@render note(false)}</div>
	</div>
{/if}
