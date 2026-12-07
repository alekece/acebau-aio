<script lang="ts">
	import { AsYouType, isValidPhoneNumber } from 'libphonenumber-js';

	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Numbers without a country prefix are read as French. */
	const COUNTRY = 'FR';

	let {
		id,
		kind,
		value = $bindable('')
	}: {
		id: string;
		kind: 'email' | 'phone';
		value?: string;
	} = $props();

	let field = $state<HTMLInputElement | null>(null);
	let invalid = $state(false);

	const errorId = $derived(`${id}-error`);

	// The error shows only once the field is left, and clears as soon as the value is fixed.
	function check() {
		if (!field) return;

		const valid =
			kind === 'email' ? field.validity.valid : value === '' || isValidPhoneNumber(value, COUNTRY);

		invalid = !valid;
	}

	function typed(text: string) {
		// Keeps only what a phone number holds and groups the digits as they are typed.
		value = kind === 'phone' ? new AsYouType(COUNTRY).input(text.replace(/[^\d+]/g, '')) : text;

		if (invalid) check();
	}
</script>

<div class="flex flex-col gap-1.5">
	<Input
		{id}
		bind:ref={field}
		bind:value={() => value, typed}
		type={kind === 'email' ? 'email' : 'tel'}
		inputmode={kind === 'email' ? 'email' : 'tel'}
		autocomplete={kind === 'email' ? 'email' : 'tel'}
		aria-invalid={invalid}
		aria-describedby={invalid ? errorId : undefined}
		onblur={check}
	/>
	{#if invalid}
		<p id={errorId} class="text-sm text-destructive">
			{kind === 'email' ? m.contact_email_invalid() : m.contact_phone_invalid()}
		</p>
	{/if}
</div>
