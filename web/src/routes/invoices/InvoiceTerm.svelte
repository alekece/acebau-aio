<script lang="ts">
	import { onMount } from 'svelte';
	import { ApiError } from '#lib/api/errors.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { financeTerms, addFinanceTerm } from '#lib/finance.js';
	import { m } from '#lib/paraglide/messages.js';
	let {
		kind,
		value = $bindable(''),
		fallback,
		preferred
	}: {
		kind: 'sales_channel' | 'payment_method';
		value?: string;
		fallback?: string;
		preferred?: string;
	} = $props();
	const label = $derived(kind === 'sales_channel' ? m.invoice_channel() : m.receipt_payment());
	let options = $state<string[]>([]);
	let error = $state('');
	let creating = $state(false);
	onMount(() => {
		financeTerms(kind).then(
			(rows) => {
				options = rows;
				if (!value && !fallback)
					value = (preferred && rows.find((v) => v === preferred)) || rows[0] || '';
			},
			(reason: unknown) => (error = ApiError.message(reason))
		);
	});
	async function add(name: string) {
		error = '';
		creating = true;
		try {
			options = [...options, await addFinanceTerm(kind, name)];
		} catch (e) {
			error = ApiError.message(e);
			value = '';
		} finally {
			creating = false;
		}
	}
</script>

<Field.Field>
	<Field.Label for={kind} required={!fallback}>{label}</Field.Label>
	<CreatableCombobox
		id={kind}
		{options}
		placeholder={fallback ?? m.recipe_choose()}
		required={!fallback}
		bind:value
		oncreate={add}
	/>
	{#if creating}<Field.Description>{m.action_pending()}</Field.Description>{/if}
	{#if error}<Field.Error>{error}</Field.Error>{/if}
</Field.Field>
