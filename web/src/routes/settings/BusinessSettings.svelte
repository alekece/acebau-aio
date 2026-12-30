<script lang="ts">
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { settled, type Autosave } from '#lib/autosave.svelte.js';
	import AddRow from '#lib/components/AddRow.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import Section from '#lib/components/Section.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';

	type BusinessSettings = components['schemas']['BusinessSettings'];
	type FiscalCategory = components['schemas']['FiscalCategory'];
	type Activity = BusinessSettings['activities'][number];

	let { autosave }: { autosave: Autosave } = $props();
	const resource = '/api/settings/business';
	const categories: Record<FiscalCategory | 'unassigned', () => string> = {
		unassigned: m.settings_fiscal_unassigned,
		bic_goods: m.settings_fiscal_bic_goods,
		bic_services: m.settings_fiscal_bic_services,
		bnc_services: m.settings_fiscal_bnc_services
	};

	let settings = $state<BusinessSettings>();
	let saved: BusinessSettings;
	let latestSave = 0;
	const pending: Record<string, number> = {};
	let loadError = $state<string>();
	let draft = $state<Activity>();
	let removing = $state<string>();
	let removalError = $state<string>();
	let savingActivity = $state(false);
	const duplicate = $derived(
		draft &&
			settings?.activities.some(
				(row) => row.activity.toLowerCase() === draft?.activity.trim().toLowerCase()
			)
	);
	const usage = $derived(new Map(settings?.activity_usage.map((row) => [row.activity, row])));
	const vatStart = $derived(
		settings?.vat_liability === 'exempt' ? null : settings?.vat_liability?.from
	);

	onMount(() => {
		void settled(resource)
			.then(() => ApiError.unwrap(api.GET(resource)))
			.then((loaded) => {
				saved = loaded;
				settings = loaded;
			})
			.catch((error: unknown) => (loadError = ApiError.message(error)));
	});

	function save(
		field: string,
		body: components['schemas']['BusinessSettingsPatch'],
		restore: (value: BusinessSettings, error: unknown) => void,
		confirmed?: (value: BusinessSettings) => void
	) {
		const edit = ++latestSave;
		pending[field] = edit;
		return autosave.save(async () => {
			try {
				saved = await ApiError.unwrap(api.PATCH(resource, { body }));
				confirmed?.(saved);
			} catch (error) {
				if (pending[field] === edit) restore(saved, error);
				// The header only shows the latest save, so report an earlier refusal separately.
				if (edit !== latestSave) toast.error(ApiError.message(error));
				throw error;
			} finally {
				if (pending[field] === edit) delete pending[field];
			}
		}, resource);
	}

	function assign(row: Activity, category: FiscalCategory | null) {
		if (row.category === category) return;
		row.category = category;
		void save(
			'activity:' + row.activity,
			{ activities: [{ activity: row.activity, category }] },
			(saved) => {
				row.category =
					saved.activities.find((item) => item.activity === row.activity)?.category ?? null;
			}
		);
	}

	async function changeActivities(business: BusinessSettings, row: Activity) {
		if (savingActivity) return;
		savingActivity = true;
		removalError = undefined;
		await save(
			'activities',
			{ activities: [row] },
			(_, error) => {
				if (!row.category) removalError = ApiError.message(error);
			},
			(confirmed) => {
				business.activities = confirmed.activities;
				business.activity_usage = confirmed.activity_usage;
				if (row.category) draft = undefined;
				else removing = undefined;
			}
		);
		savingActivity = false;
	}
</script>

{#snippet categoryField(
	label: string,
	value: FiscalCategory | null,
	clearable: boolean,
	choose: (next: FiscalCategory | null) => void
)}
	<Select.Root
		type="single"
		disabled={savingActivity}
		value={value ?? 'unassigned'}
		onValueChange={(v: string) => {
			if (Object.hasOwn(categories, v)) choose(v === 'unassigned' ? null : (v as FiscalCategory));
		}}
	>
		<Select.Trigger aria-label={label} class="w-full max-sm:max-w-36">
			<span class="truncate">{categories[value ?? 'unassigned']()}</span>
		</Select.Trigger>
		<Select.Content>
			{#each Object.entries(categories) as [key, caption] (key)}
				{#if clearable || key !== 'unassigned'}
					<Select.Item value={key} label={caption()} />
				{/if}
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

{#if settings}
	{const business = $derived(settings)}
	<div class="grid gap-6 xl:grid-cols-[minmax(18rem,1fr)_minmax(0,2fr)]">
		<Section title={m.settings_business_dates()} padded>
			<div class="grid gap-4">
				<Field.Field>
					<Field.Label for="trade-name">{m.settings_trade_name()}</Field.Label>
					<Input
						id="trade-name"
						value={business.trade_name ?? ''}
						onchange={({ currentTarget }: { currentTarget: HTMLInputElement }) => {
							business.trade_name = currentTarget.value.trim() || null;
							void save('trade_name', { trade_name: business.trade_name }, (saved) => {
								business.trade_name = saved.trade_name;
							});
						}}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="business-start">{m.settings_business_start()}</Field.Label>
					<Input
						id="business-start"
						type="date"
						value={business.business_start ?? ''}
						aria-describedby={business.business_start ? undefined : 'business-start-unknown'}
						onchange={({ currentTarget }: { currentTarget: HTMLInputElement }) => {
							if (currentTarget.validity.badInput) return;
							business.business_start = currentTarget.value || null;
							void save('business_start', { business_start: business.business_start }, (saved) => {
								business.business_start = saved.business_start;
							});
						}}
					/>
					{#if !business.business_start}
						<Field.Description id="business-start-unknown">
							{m.settings_date_unknown()}
						</Field.Description>
					{/if}
				</Field.Field>
				<Field.Field>
					<Field.Label for="vat-start" hint={m.settings_vat_start_hint()}>
						{m.settings_vat_start()}
					</Field.Label>
					<Input
						id="vat-start"
						type="date"
						value={vatStart ?? ''}
						aria-describedby={vatStart ? undefined : 'vat-start-hint'}
						onchange={({ currentTarget }: { currentTarget: HTMLInputElement }) => {
							if (currentTarget.validity.badInput) return;
							business.vat_liability = currentTarget.value
								? { from: currentTarget.value }
								: 'exempt';
							void save('vat_liability', { vat_liability: business.vat_liability }, (saved) => {
								business.vat_liability = saved.vat_liability;
							});
						}}
					/>
					{#if !vatStart}<span id="vat-start-hint" class="sr-only">
							{m.settings_vat_start_hint()}
						</span>{/if}
				</Field.Field>
			</div>
		</Section>
		<Section title={m.settings_fiscal_categories()}>
			<Table.Root>
				<Table.Header>
					<Table.Row class="bg-muted/50">
						<Table.Head>{m.receipt_activity()}</Table.Head>
						<Table.Head>{m.settings_activity_category()}</Table.Head>
						<Table.Head class="text-right max-sm:hidden">{m.settings_used_by()}</Table.Head>
						<Table.Head class="w-10"><span class="sr-only">{m.row_actions()}</span></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#if draft}
						{const row = $derived(draft)}
						<Table.Row class={editableRow} data-pending>
							<Table.Cell class={requiredCell(true)}>
								<Input
									aria-label={m.receipt_activity()}
									placeholder={m.receipt_activity()}
									aria-invalid={duplicate || undefined}
									disabled={savingActivity}
									bind:value={row.activity}
									onkeydown={(event: KeyboardEvent) => {
										if (event.key === 'Escape') draft = undefined;
									}}
								/>
								{#if duplicate}<p class="text-xs whitespace-normal text-destructive" role="alert">
										{m.settings_activity_duplicate()}
									</p>{/if}
							</Table.Cell>
							<Table.Cell class={requiredCell(true)}>
								{@render categoryField(
									m.settings_activity_category(),
									row.category,
									false,
									(category) => (row.category = category)
								)}
							</Table.Cell>
							<Table.Cell class="max-sm:hidden" />
							<Table.Cell class="max-sm:px-1">
								<RowEditActions
									pending
									ready={!!row.activity.trim() && !!row.category && !duplicate && !savingActivity}
									onconfirm={() =>
										changeActivities(business, {
											activity: row.activity.trim(),
											category: row.category
										})}
									oncancel={() => {
										if (!savingActivity) draft = undefined;
									}}
									onremove={() => {}}
								/>
							</Table.Cell>
						</Table.Row>
					{:else}
						<AddRow
							columns={4}
							label={m.settings_add_activity()}
							onclick={() => (draft = { activity: '', category: null })}
						/>
					{/if}
					{#each business.activities as row (row.activity)}
						{const counts = $derived(usage.get(row.activity))}
						<Table.Row class={editableRow}>
							<Table.Cell class="font-medium wrap-anywhere whitespace-normal">
								{row.activity}
							</Table.Cell>
							<Table.Cell>
								{@render categoryField(row.activity, row.category, !!counts, (category) =>
									assign(row, category)
								)}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums max-sm:hidden">
								{counts ? counts.invoices + counts.receipts + counts.purchases : 0}
							</Table.Cell>
							<Table.Cell class="max-sm:px-1">
								<IconButton
									tone="destructive"
									label={m.delete_title({ name: row.activity })}
									disabled={!row.category || savingActivity}
									onclick={() => {
										removalError = undefined;
										removing = row.activity;
									}}
								>
									<TrashIcon />
								</IconButton>
							</Table.Cell>
						</Table.Row>
					{:else}
						{#if !draft}
							<Table.Row>
								<Table.Cell colspan={4} class="text-muted-foreground">
									{m.settings_fiscal_no_activities()}
								</Table.Cell>
							</Table.Row>
						{/if}
					{/each}
				</Table.Body>
			</Table.Root>
		</Section>
	</div>

	{#if removing}
		{const activity = $derived(removing)}
		{const counts = $derived(usage.get(activity))}
		<AlertDialog.Root
			open
			onOpenChange={(open) => {
				if (!open && !savingActivity) removing = undefined;
			}}
		>
			<AlertDialog.Content>
				<AlertDialog.Header>
					<AlertDialog.Title>{m.delete_title({ name: activity })}</AlertDialog.Title>
					<AlertDialog.Description>
						{counts ? m.settings_activity_keep() : m.deletion_description()}
					</AlertDialog.Description>
				</AlertDialog.Header>
				{#if counts}
					<dl class="space-y-2 text-sm">
						{#each [[m.invoices(), counts.invoices], [m.invoice_payments(), counts.receipts], [m.purchases(), counts.purchases]] as [label, count] (label)}
							<div class="flex justify-between">
								<dt>{label}</dt>
								<dd class="font-semibold tabular-nums">{count}</dd>
							</div>
						{/each}
					</dl>
				{/if}
				{#if removalError}
					<p role="alert" class="text-sm text-destructive">{removalError}</p>
				{/if}
				<AlertDialog.Footer>
					<AlertDialog.Cancel disabled={savingActivity}>{m.cancel()}</AlertDialog.Cancel>
					<Button
						disabled={savingActivity}
						variant="destructive"
						onclick={() => changeActivities(business, { activity, category: null })}
					>
						{counts ? m.settings_remove_category() : m.delete()}
					</Button>
				</AlertDialog.Footer>
			</AlertDialog.Content>
		</AlertDialog.Root>
	{/if}
{:else if loadError}
	<p class="text-sm text-destructive" role="alert">{loadError}</p>
{/if}
