<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import FileIcon from '@lucide/svelte/icons/file-text';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import ReplaceIcon from '@lucide/svelte/icons/replace';
	import Big from 'big.js';

	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { fileContent, fileUpload, getFile } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import PurchaseAttach from './PurchaseAttach.svelte';
	import PurchasePreview from './PurchasePreview.svelte';
	import {
		boxes,
		fields,
		payment,
		type Amounts,
		type Purchase,
		type PurchaseRow
	} from './purchases.js';
	let {
		row,
		values = $bindable(),
		amounts,
		saving,
		onchange,
		onsaved
	}: {
		row: PurchaseRow;
		values: Purchase;
		amounts?: Promise<Amounts>;
		saving: boolean;
		onchange: () => void;
		onsaved: (row: PurchaseRow) => void;
	} = $props();

	const evidence = $derived(row.evidence_ids[0]);
	const file = $derived(evidence && getFile(evidence));
	let fileInput = $state<HTMLInputElement>();
	let preview = $state(false);
	let attaching = $state<File>();
	let uploading = $state(false);
	let error = $state('');

	async function upload(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		const chosen = input.files?.[0];
		input.value = '';
		if (!chosen || uploading) return;
		error = '';
		if (row.payment.net == null) {
			attaching = chosen;
			return;
		}
		uploading = true;
		try {
			const proof = await ApiError.unwrap(
				api.POST('/api/purchases/{purchase_id}/evidence', {
					params: { path: { purchase_id: row.id } },
					...fileUpload(chosen)
				})
			);
			onsaved({ ...row, evidence_ids: [proof.id, ...row.evidence_ids] });
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			uploading = false;
		}
	}
</script>

<div class="grid min-w-0 gap-4 lg:grid-rows-[1fr_auto]">
	<Section title={m.purchase_evidence()} padded>
		<input
			hidden
			type="file"
			aria-label={evidence ? m.purchase_replace() : m.purchase_attach()}
			accept=".pdf,.png,.jpeg,.jpg"
			bind:this={fileInput}
			onchange={upload}
		/>
		<div class="flex flex-1 items-center gap-1">
			{#if evidence}
				<FileIcon class="mr-1 size-4 shrink-0 text-muted-foreground" />
				<span class="mr-auto truncate font-medium">
					{#await file}
						{m.action_pending()}
					{:then proof}
						{proof && proof.name}
					{:catch e}
						<span role="alert">{ApiError.message(e)}</span>
					{/await}
				</span>
				<IconButton label={m.file_library_preview()} onclick={() => (preview = true)}>
					<EyeIcon />
				</IconButton>
				<IconButton label={m.download()} href={fileContent(evidence)} download="">
					<DownloadIcon />
				</IconButton>
				<IconButton
					label={m.purchase_replace()}
					disabled={saving || uploading}
					onclick={() => fileInput?.click()}
				>
					<ReplaceIcon />
				</IconButton>
			{:else}
				<Button
					id="proof"
					variant="outline"
					disabled={saving || uploading}
					onclick={() => fileInput?.click()}
				>
					<PaperclipIcon />{m.purchase_attach()}
				</Button>
			{/if}
		</div>
		{#if evidence}
			<Field.Field class="mt-3">
				<Field.Label for="purchase-issue_date">{fields.issue_date()}</Field.Label>
				<Input id="purchase-issue_date" type="date" bind:value={values.issue_date} {onchange} />
			</Field.Field>
		{/if}
		{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	</Section>
	<Section title={m.purchase_vat_deduction()} padded>
		<div class="grid gap-4 sm:grid-cols-2" {onchange}>
			<Field.Field>
				<Field.Label for="deductible">{fields.retained_vat()}</Field.Label>
				<InputGroup.Root class="bg-muted/50">
					{#await amounts}
						<InputGroup.Input id="deductible" disabled />
					{:then result}
						{@const amount = result && payment(values, result, row.payment).retained_vat}
						<InputGroup.Input
							id="deductible"
							disabled
							class="disabled:opacity-100"
							value={amount ? new Big(amount).toFixed(2).replace('.', ',') : '—'}
						/>
					{:catch}
						<InputGroup.Input id="deductible" disabled />
					{/await}
					<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
				</InputGroup.Root>
			</Field.Field>
			<Field.Field>
				<Field.Label for="share" required>{fields.professional_share()}</Field.Label>
				<QuantityInput
					id="share"
					required
					units={[{ label: m.unit_percent(), factor: 0.01 }]}
					bind:value={values.professional_share}
				/>
			</Field.Field>
			{#if values.vat_box}
				<Field.Field class={row.claimed_month ? '' : 'col-span-full'}>
					<Field.Label for="box" required>{fields.vat_box()}</Field.Label>
					<Select.Root
						type="single"
						required
						value={values.vat_box}
						onValueChange={(v) => {
							values.vat_box = v as Purchase['vat_box'];
							onchange();
						}}
					>
						<Select.Trigger class="w-full min-w-0" id="box">
							<span class="truncate">{boxes[values.vat_box]()}</span>
						</Select.Trigger>
						<Select.Content>
							{#each Object.entries(boxes) as [value, label] (value)}
								<Select.Item {value} label={label()} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			{/if}
			{#if row.claimed_month}
				<div class="grid content-center gap-2">
					<span class="font-medium">{fields.deduction_month()}</span><span>
						{row.claimed_month.slice(0, 7)}
					</span>
				</div>
			{/if}
		</div>
	</Section>
</div>

{#if preview}<PurchasePreview {row} onclose={() => (preview = false)} />{/if}
{#if attaching}
	<PurchaseAttach
		file={attaching}
		rows={[row]}
		onsaved={(saved: PurchaseRow) => {
			attaching = undefined;
			onsaved(saved);
		}}
		onclose={() => (attaching = undefined)}
	/>
{/if}
