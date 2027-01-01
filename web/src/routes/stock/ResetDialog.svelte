<script lang="ts">
	import { getAbortSignal } from 'svelte';
	import { ApiError } from '#lib/api/errors.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { nameOf, preview, record, reference, type Batch } from './movements.js';
	import { quantity, type StockItem } from './stock.svelte.js';

	let {
		item,
		environmentId,
		onclose
	}: {
		item: StockItem;
		environmentId: number;
		onclose: (refresh: boolean) => void;
	} = $props();

	const batch: Batch = $derived({
		operation: 'reset',
		lines: [
			{
				reference: reference(item),
				quantity: '0',
				unit: item.unit,
				expected_movement_id: item.last_movement_id
			}
		]
	});
	const check = $derived(
		preview(environmentId, batch, getAbortSignal()).then(
			({ lines }) => ({ effect: lines[0], error: undefined }),
			(error: unknown) => ({ effect: undefined, error: ApiError.message(error) })
		)
	);
	let failure = $state<string>();
	let saving = $state(false);

	async function reset() {
		saving = true;
		try {
			await record(environmentId, batch);
			onclose(true);
		} catch (error) {
			failure = ApiError.message(error);
			throw error;
		} finally {
			saving = false;
		}
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && !saving && onclose(true)}>
	<Dialog.Content showCloseButton={!saving}>
		{#await check}
			<Dialog.Title>{m.stock_loading()}</Dialog.Title>
		{:then result}
			{const error = $derived(failure ?? result.error)}
			<Dialog.Header>
				<Dialog.Title>{error ? m.stock_reset_blocked() : m.stock_reset_title()}</Dialog.Title>
				<Dialog.Description>{nameOf(item)}</Dialog.Description>
			</Dialog.Header>
			{#if result.effect && !error}
				<p class="text-lg font-medium tabular-nums">
					{quantity(result.effect.before.physical, item.unit)} → {quantity(
						result.effect.after.physical,
						item.unit
					)}
				</p>
				<p>{m.stock_reset_explanation()}</p>
				<Dialog.Footer>
					<Button variant="outline" disabled={saving} onclick={() => onclose(false)}>
						{m.cancel()}
					</Button>
					<ActionButton variant="destructive" action={reset}>{m.stock_reset()}</ActionButton>
				</Dialog.Footer>
			{:else}
				<p role="alert">{error}</p>
				<Dialog.Footer>
					<Button variant="outline" onclick={() => onclose(true)}>{m.close()}</Button>
				</Dialog.Footer>
			{/if}
		{/await}
	</Dialog.Content>
</Dialog.Root>
