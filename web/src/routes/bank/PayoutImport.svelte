<script lang="ts">
	import BanknoteArrowDown from '@lucide/svelte/icons/banknote-arrow-down';
	import { onDestroy } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../accounting/book.js';

	let { hasAccount, onchange }: { hasAccount: boolean; onchange: () => void | Promise<void> } =
		$props();
	let input = $state<HTMLInputElement | null>(null);
	let open = $state(false);
	let saving = $state(false);
	let error = $state('');
	let preview = $state.raw<components['schemas']['PayoutPreview']>();
	let linked = $state.raw<string[]>([]);
	let csv = '';
	let request: AbortController | undefined;
	onDestroy(() => request?.abort());

	function setOpen(next: boolean) {
		if (saving) return;
		open = next;
		if (!next) {
			request?.abort();
			csv = '';
			error = '';
			preview = undefined;
			linked = [];
		}
	}

	async function read(file: File) {
		const controller = new AbortController();
		request = controller;
		open = true;
		try {
			if (file.size > 2 * 1024 * 1024) throw new ApiError('file_too_large');
			const content = await file.text();
			if (controller.signal.aborted) return;
			csv = content;
			const result = await ApiError.unwrap(
				api.POST('/api/bank-payouts/preview', { body: { csv }, signal: controller.signal })
			);
			if (!controller.signal.aborted) preview = result;
		} catch (reason) {
			if (!controller.signal.aborted)
				error =
					reason instanceof ApiError && reason.code === 'invalid_input'
						? m.payout_invalid()
						: ApiError.message(reason);
		}
	}

	async function confirm(movement: number, payout: string) {
		saving = true;
		error = '';
		try {
			await ApiError.unwrap(
				api.PUT('/api/bank-movements/{movement_id}/payout', {
					params: { path: { movement_id: movement } },
					body: { file: { csv }, payout_id: payout }
				})
			);
			linked = [...linked, payout];
			await onchange();
		} catch (reason) {
			error =
				reason instanceof ApiError && reason.code === 'invalid_input'
					? m.payout_stale()
					: ApiError.message(reason);
		} finally {
			saving = false;
		}
	}
</script>

{#if !open}
	<Input
		type="file"
		class="hidden"
		bind:ref={input}
		accept=".csv,text/csv"
		aria-label={m.payout_import()}
		onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
			const file = event.currentTarget.files?.[0];
			if (file) void read(file);
		}}
	/>
{/if}
<Button
	variant="outline"
	onclick={() => (hasAccount ? input?.click() : toast.info(m.payout_statement_first()))}
>
	<BanknoteArrowDown />{m.payout_import()}
</Button>

<Dialog.Root {open} onOpenChange={setOpen}>
	<Dialog.Content class="sm:max-w-3xl" showCloseButton={!saving}>
		<Dialog.Header class="pr-6">
			<Dialog.Title>{m.payout_review()}</Dialog.Title>
			{#if error}<p role="alert" class="text-sm text-destructive">{error}</p>{/if}
		</Dialog.Header>
		<Dialog.Body class="min-w-0 space-y-3">
			{#if preview}
				{#if preview.transactions.length}
					<div class="overflow-hidden rounded-lg border">
						<Table.Root>
							<Table.Header>
								<Table.Row class="bg-muted/50">
									<Table.Head>{m.payout_order()}</Table.Head>
									<Table.Head class="text-right">{m.payout_gross()}</Table.Head>
									<Table.Head class="text-right">{m.payout_fee()}</Table.Head>
									<Table.Head class="text-right">{m.payout_net()}</Table.Head>
									<Table.Head>{m.bank_match()}</Table.Head>
									<Table.Head class="text-right">{m.row_actions()}</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each preview.transactions as { payout, credit } (payout.id)}
									<Table.Row>
										<Table.Cell>
											{payout.order}
											<div class="text-xs text-muted-foreground">{bookDate(payout.date)}</div>
										</Table.Cell>
										{#each [payout.gross, payout.fee, payout.net] as price, i (i)}
											<Table.Cell class="text-right tabular-nums">{money(price)}</Table.Cell>
										{/each}
										<Table.Cell class="max-w-44 whitespace-normal">
											{#if credit}
												{credit.description}
												<div class="text-xs text-muted-foreground">
													{bookDate(credit.booked_on)}
												</div>
											{:else}<span class="text-muted-foreground">{m.payout_missing()}</span>{/if}
										</Table.Cell>
										<Table.Cell class="text-right">
											{#if linked.includes(payout.id)}
												{m.payout_linked()}
											{:else if credit}
												<Button
													variant="outline"
													size="sm"
													disabled={saving}
													onclick={() => confirm(credit.id, payout.id)}
												>
													{m.payout_link()}
												</Button>
											{/if}
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					</div>
				{:else}<p>{m.payout_empty()}</p>{/if}
				{#if preview.skipped}
					<p class="text-sm text-muted-foreground">
						{m.payout_skipped({ count: preview.skipped })}
					</p>
				{/if}
			{:else if !error}<p role="status">{m.action_pending()}</p>{/if}
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" disabled={saving} onclick={() => setOpen(false)}>
				{m.close()}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
