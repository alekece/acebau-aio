<script lang="ts">
	import MailIcon from '@lucide/svelte/icons/mail';
	import PhoneIcon from '@lucide/svelte/icons/phone';

	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Phone numbers with an optional country prefix and the usual separators. */
	const PHONE = '\\+?[0-9][0-9 .()\\-]{5,19}';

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

	// The browser decides validity; it is shown only once the person has left the field, as :user-invalid does.
	function check() {
		invalid = field !== null && !field.validity.valid;
	}
</script>

<div class="group/contact flex flex-col gap-1.5">
	<InputGroup.Root>
		<InputGroup.Addon>
			{#if kind === 'email'}<MailIcon />{:else}<PhoneIcon />{/if}
		</InputGroup.Addon>
		<InputGroup.Input
			{id}
			bind:ref={field}
			bind:value
			type={kind === 'email' ? 'email' : 'tel'}
			autocomplete={kind === 'email' ? 'email' : 'tel'}
			pattern={kind === 'phone' ? PHONE : undefined}
			aria-invalid={invalid}
			aria-describedby={invalid ? errorId : undefined}
			onblur={check}
			oninput={() => invalid && check()}
		/>
	</InputGroup.Root>
	{#if invalid}
		<p id={errorId} class="text-sm text-destructive">
			{kind === 'email' ? m.contact_email_invalid() : m.contact_phone_invalid()}
		</p>
	{/if}
</div>
