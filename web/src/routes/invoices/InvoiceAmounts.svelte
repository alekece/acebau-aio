<script lang="ts">
	import { untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { breakdown, type Invoice } from './invoices.js';

	let {
		issued = $bindable(),
		gross = $bindable(),
		savedGross
	}: {
		issued: Pick<Invoice['issued'], 'net' | 'vat' | 'lines'>;
		gross?: string;
		savedGross?: string;
	} = $props();
	const id = $props.id();

	let amountsError = $state('');
	const savedBreakdown = untrack(() =>
		savedGross === undefined ? undefined : JSON.stringify(breakdown(issued))
	);
	let shown = $state<string | undefined>(untrack(() => savedGross ?? ''));
	const format = $derived(
		new Intl.NumberFormat(getLocale(), {
			minimumFractionDigits: 2,
			maximumFractionDigits: 2,
			useGrouping: false
		})
	);
	$effect(() => {
		const body = breakdown(issued);
		const complete = body.lines.every((line) => line.description && line.net && line.vat);
		amountsError = '';
		if (JSON.stringify(body) === savedBreakdown) {
			gross = savedGross;
			shown = savedGross;
			return;
		}
		gross = undefined;
		if (!body.net || !body.vat) {
			shown = '';
			return;
		}
		const controller = new AbortController();
		const signal = controller.signal;
		// Keep the gross preview visible while a line is still being entered.
		if (!complete) body.lines = [];
		const timer = setTimeout(() => {
			ApiError.unwrap(api.POST('/api/invoices/amounts', { body, signal })).then(
				(result) => {
					if (signal.aborted) return;
					shown = result.gross;
					if (complete && result.lines_agree) gross = result.gross;
					if (!result.lines_agree) amountsError = m.invoice_totals_mismatch();
				},
				(e: unknown) => {
					if (signal.aborted) return;
					shown = '';
					amountsError =
						e instanceof ApiError && e.code === 'invalid_input'
							? m.invoice_input_amounts()
							: ApiError.message(e);
				}
			);
		}, 150);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	});
</script>

<div class="grid grid-cols-3 gap-3 pt-1">
	{#each ['net', 'vat'] as const as key (key)}
		<Field.Field>
			<Field.Label for={id + key} required>
				{key === 'net' ? m.receipt_net() : m.settings_vat()}
			</Field.Label><InputGroup.Root>
				<InputGroup.Input
					id={id + key}
					required
					inputmode="decimal"
					bind:value={issued[key]}
				/><InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
			</InputGroup.Root>
		</Field.Field>
	{/each}
	<Field.Field>
		<Field.Label for={id + 'gross'}>{m.receipt_gross()}</Field.Label>
		<InputGroup.Root class="bg-muted">
			<InputGroup.Input
				id={id + 'gross'}
				value={shown ? exactly(format, shown) : ''}
				class="font-medium disabled:opacity-100"
				disabled
			/><InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
		</InputGroup.Root>
	</Field.Field>
</div>
{#if amountsError}<p role="alert" class="text-destructive">{amountsError}</p>{/if}
