<script lang="ts">
	import UploadIcon from '@lucide/svelte/icons/upload';
	import { onDestroy } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { encodeOriginal, fileContent, PDF_PREVIEW_LIMIT } from '#lib/files.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { bookDate } from '../accounting/book.js';
	import { account } from './bank.js';

	type Preview = components['schemas']['Preview'];
	type Review = { file: components['schemas']['JsonFile']; preview: Preview };
	let { onimported }: { onimported: () => Promise<void> } = $props();

	let open = $state(false);
	let input = $state<HTMLInputElement | null>(null);
	let trigger = $state<HTMLButtonElement | null>(null);
	let selection = $state(0);
	let review = $state.raw<Review>();
	let reading = $state(false);
	let saving = $state(false);
	let error = $state('');
	let request: AbortController | undefined;
	onDestroy(() => request?.abort());

	function reset() {
		request?.abort();
		review = undefined;
		reading = false;
		error = '';
	}

	function setOpen(next: boolean) {
		if (!next && saving) return;
		open = next;
		if (!next) reset();
	}

	function focusReview(element: HTMLElement) {
		if (review && !saving) element.focus();
	}

	function previewError(preview: Exclude<Preview, { status: 'parsed' }>) {
		switch (preview.status) {
			case 'unsupported':
				return m.bank_import_unsupported();
			case 'rejected':
				return m.bank_import_rejected(preview.source);
			case 'balance':
				return m.bank_import_bad_balance(preview.source);
			case 'totals':
				return m.bank_import_bad_totals({ page: preview.page });
		}
	}

	async function previewFile(selected: File) {
		reset();
		open = true;
		reading = true;
		const controller = (request = new AbortController());
		try {
			if (selected.size > PDF_PREVIEW_LIMIT) throw new ApiError('file_too_large');
			const file = await encodeOriginal(selected);
			if (controller.signal.aborted) return;
			const preview = await ApiError.unwrap(
				api.POST('/api/bank-statements/preview', { body: file, signal: controller.signal })
			);
			if (controller.signal.aborted) return;
			review = { file, preview };
		} catch (reason) {
			if (!controller.signal.aborted)
				error = reason instanceof ApiError ? ApiError.message(reason) : m.bank_import_unreadable();
		} finally {
			if (!controller.signal.aborted) reading = false;
		}
	}

	async function confirm() {
		if (!review || saving || error) return;
		const { file, preview } = review;
		if (preview.status !== 'parsed' || !preview.confirmation || preview.original != null) return;
		const controller = (request = new AbortController());
		saving = true;
		try {
			await ApiError.unwrap(
				api.POST('/api/bank-statements', {
					body: { file, confirmation: preview.confirmation },
					signal: controller.signal
				})
			);
		} catch (reason) {
			if (!controller.signal.aborted) {
				error =
					reason instanceof ApiError && reason.code === 'invalid_input'
						? m.bank_import_stale()
						: ApiError.message(reason);
				saving = false;
			}
			return;
		}
		if (controller.signal.aborted) return;
		await onimported();
		saving = false;
		setOpen(false);
	}
</script>

{#key selection}
	<Input
		bind:ref={input}
		class="hidden"
		type="file"
		accept=".pdf,application/pdf"
		aria-label={m.bank_import_file()}
		onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
			const selected = event.currentTarget.files?.[0];
			selection++;
			if (selected) void previewFile(selected);
		}}
	/>
{/key}
<Button bind:ref={trigger} onclick={() => input?.click()}><UploadIcon />{m.bank_import()}</Button>

<Dialog.Root {open} onOpenChange={setOpen}>
	<Dialog.Content
		class={review?.preview.status === 'parsed' ? 'sm:max-w-2xl' : ''}
		onCloseAutoFocus={(event: Event) => {
			event.preventDefault();
			trigger?.focus();
		}}
		showCloseButton={!saving}
		escapeKeydownBehavior={saving ? 'ignore' : 'close'}
		interactOutsideBehavior={saving ? 'ignore' : 'close'}
	>
		<Dialog.Header class="min-w-0 pr-6">
			{#key review}<div tabindex="-1" class="outline-none" {@attach focusReview}>
					<Dialog.Title>{review ? m.bank_import_review() : m.bank_import()}</Dialog.Title>
					<Dialog.Description class="mt-1 wrap-anywhere">
						{review?.file.name ?? m.bank_import_format()}
					</Dialog.Description>
				</div>{/key}
			{#if review && error}<p role="alert" class="text-destructive">{error}</p>{/if}
		</Dialog.Header>
		{#if review}
			{const preview = $derived(review.preview)}
			<Dialog.Body class="min-w-0 space-y-4">
				{#if preview.status === 'parsed'}
					{#if preview.original != null}
						<p>
							{m.bank_import_already()}
							<Button
								variant="link"
								class="h-auto p-0"
								href={fileContent(preview.original)}
								download=""
							>
								{m.bank_import_original()}
							</Button>
						</p>
					{:else if !preview.confirmation}
						<p role="alert" class="text-destructive">{m.bank_import_blocked()}</p>
					{/if}
					{#each preview.sections as { statement, overlaps } (account(statement))}
						{const money = $derived(
							new Intl.NumberFormat(getLocale(), {
								style: 'currency',
								currency: statement.currency
							})
						)}
						{const signed = $derived(
							new Intl.NumberFormat(getLocale(), {
								style: 'currency',
								currency: statement.currency,
								signDisplay: 'exceptZero'
							})
						)}
						<section class="min-w-0 space-y-3 rounded-lg border p-3">
							<div>
								<h3 class="font-semibold wrap-anywhere">{account(statement)}</h3>
								<p class="text-muted-foreground">
									{bookDate(statement.start)} – {bookDate(statement.end)}
								</p>
							</div>
							<div>
								<p class="font-semibold">{m.bank_import_balanced()}</p>
								<dl class="grid grid-cols-2 gap-2 sm:grid-cols-4">
									<div>
										<dt>{m.bank_import_opening()}</dt>
										<dd>{exactly(money, statement.opening)}</dd>
									</div>
									<div>
										<dt>{m.bank_import_incoming()}</dt>
										<dd>{exactly(money, statement.incoming)}</dd>
									</div>
									<div>
										<dt>{m.bank_import_outgoing()}</dt>
										<dd>{exactly(money, statement.outgoing)}</dd>
									</div>
									<div>
										<dt>{m.bank_import_closing()}</dt>
										<dd>{exactly(money, statement.closing)}</dd>
									</div>
								</dl>
							</div>
							<div>
								<p class="font-semibold">{m.bank_import_overlaps()}</p>
								<ul class="space-y-1">
									{#each overlaps as overlap (overlap.file_id)}
										<li class={{ 'text-destructive': !overlap.agrees }}>
											{bookDate(overlap.start)} – {bookDate(overlap.end)} ·
											{overlap.agrees
												? m.bank_import_overlap_agrees()
												: m.bank_import_overlap_conflict()}
											<Button
												variant="link"
												class="h-auto p-0"
												href={fileContent(overlap.file_id)}
												download=""
											>
												{m.bank_import_original()}
											</Button>
										</li>
									{:else}
										<li class="text-muted-foreground">{m.bank_import_no_overlap()}</li>
									{/each}
								</ul>
							</div>
							<Table.Root class="table-fixed" aria-label={m.bank_transactions()}>
								<Table.Header>
									<Table.Row>
										<Table.Head class="w-24 max-sm:hidden">{m.bank_date()}</Table.Head>
										<Table.Head>{m.bank_description()}</Table.Head>
										<Table.Head class="w-[36%] text-right sm:w-[25%]">{m.bank_amount()}</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each statement.movements as movement (`${movement.source.page}:${movement.source.row}`)}
										<Table.Row>
											<Table.Cell class="max-sm:hidden">{bookDate(movement.date)}</Table.Cell>
											<Table.Cell class="wrap-anywhere whitespace-normal">
												<span class="block text-xs text-muted-foreground sm:hidden">
													{bookDate(movement.date)}
												</span>
												{movement.description}
											</Table.Cell>
											<Table.Cell class="text-right wrap-anywhere whitespace-normal tabular-nums">
												{exactly(signed, movement.amount)}
											</Table.Cell>
										</Table.Row>
									{:else}
										<Table.Row>
											<Table.Cell colspan={3}>{m.bank_none()}</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						</section>
					{/each}
				{:else}
					<p role="alert" class="text-destructive">{previewError(preview)}</p>
				{/if}
			</Dialog.Body>
			<Dialog.Footer>
				<Button variant="ghost" onclick={() => input?.click()} disabled={saving}>
					{m.bank_import_back()}
				</Button>
				<Button variant="outline" onclick={() => setOpen(false)} disabled={saving}>
					{m.cancel()}
				</Button>
				{#if preview.status === 'parsed' && preview.original == null && preview.confirmation && !error}
					<Button onclick={confirm} disabled={saving}>
						{saving ? m.action_pending() : m.bank_import_confirm()}
					</Button>
				{/if}
			</Dialog.Footer>
		{:else}
			{#if reading}<p role="status">{m.action_pending()}</p>{/if}
			{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={() => setOpen(false)}>{m.cancel()}</Button>
				{#if error}<Button onclick={() => input?.click()}>{m.bank_import()}</Button>{/if}
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
