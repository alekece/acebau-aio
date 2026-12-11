<script lang="ts">
	import { AsYouType, isValidPhoneNumber, validatePhoneNumberLength } from 'libphonenumber-js';

	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Numbers without a country prefix are read as French. */
	const COUNTRY = 'FR';

	let {
		id,
		kind,
		value = $bindable(''),
		invalid = $bindable(false)
	}: {
		id: string;
		kind: 'email' | 'phone';
		value?: string;
		invalid?: boolean;
	} = $props();

	let field = $state<HTMLInputElement | null>(null);
	let rejected = $state(false);

	const errorId = $derived(`${id}-error`);

	// The error shows only once the field is left, and clears as soon as the value is fixed.
	function check() {
		if (!field) return;

		const valid =
			kind === 'email' ? field.validity.valid : value === '' || isValidPhoneNumber(value, COUNTRY);

		invalid = rejected || !valid;
	}

	function typed(text: string) {
		if (kind === 'email') {
			value = text;
		} else {
			// Keeps only what a phone number holds, refuses digits past its length and groups them as they are typed.
			const digits = text.replace(/[^\d+]/g, '');

			// A number too long to be valid, such as a pasted one, is refused and said so.
			rejected = validatePhoneNumberLength(digits, COUNTRY) === 'TOO_LONG';

			if (rejected) {
				value = text;
				invalid = true;
				if (field) field.value = value;

				return;
			}

			value = new AsYouType(COUNTRY).input(digits);
			if (field) field.value = value;
		}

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
