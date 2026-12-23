<script lang="ts">
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { settled, type Autosave } from '#lib/autosave.svelte.js';
	import Section from '#lib/components/Section.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	type BusinessSettings = components['schemas']['BusinessSettings'];
	type FiscalCategory = components['schemas']['FiscalCategory'];
	type VatLiability = components['schemas']['VatLiability'];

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
	const exempt = $derived(settings?.vat_liability === 'exempt');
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
		restore: (value: BusinessSettings) => void
	) {
		const edit = ++latestSave;
		pending[field] = edit;
		void autosave.save(async () => {
			try {
				saved = await ApiError.unwrap(api.PATCH(resource, { body }));
			} catch (error) {
				if (pending[field] === edit) restore(saved);
				// The header only shows the latest save, so report an earlier refusal separately.
				if (edit !== latestSave) toast.error(ApiError.message(error));
				throw error;
			} finally {
				if (pending[field] === edit) delete pending[field];
			}
		}, resource);
	}

	function saveVatLiability(business: BusinessSettings, value: VatLiability | null) {
		business.vat_liability = value;
		save('vat_liability', { vat_liability: value }, (saved) => {
			business.vat_liability = saved.vat_liability;
		});
	}
</script>

{#if settings}
	{@const business = settings}
	<div class="grid items-start gap-6 xl:grid-cols-2">
		<Section title={m.settings_business_dates()} padded>
			<div class="grid gap-4">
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
							save('business_start', { business_start: business.business_start }, (saved) => {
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
					<Field.Label for="vat-start">{m.settings_vat_start()}</Field.Label>
					<Input
						id="vat-start"
						type="date"
						value={vatStart ?? ''}
						disabled={exempt}
						aria-describedby={vatStart || exempt ? undefined : 'vat-start-unknown'}
						onchange={({ currentTarget }: { currentTarget: HTMLInputElement }) => {
							if (currentTarget.validity.badInput) return;
							saveVatLiability(
								business,
								currentTarget.value ? { from: currentTarget.value } : null
							);
						}}
					/>
					{#if !vatStart && !exempt}
						<Field.Description id="vat-start-unknown">
							{m.settings_date_unknown()}
						</Field.Description>
					{/if}
				</Field.Field>
				<Field.Field orientation="horizontal">
					<Checkbox
						id="vat-exempt"
						checked={exempt}
						onCheckedChange={(checked) => saveVatLiability(business, checked ? 'exempt' : null)}
					/>
					<Field.Label for="vat-exempt">{m.settings_vat_exempt()}</Field.Label>
				</Field.Field>
			</div>
		</Section>
		<Section title={m.settings_fiscal_categories()} padded>
			<div class="grid gap-4">
				{#each business.activities as activity, index (activity.activity)}
					{@const id = `fiscal-category-${index}`}
					<Field.Field>
						<Field.Label for={id} class="wrap-anywhere">{activity.activity}</Field.Label>
						<Select.Root
							type="single"
							value={activity.category ?? 'unassigned'}
							onValueChange={(value: string) => {
								if (!Object.hasOwn(categories, value)) return;
								const category = value === 'unassigned' ? null : (value as FiscalCategory);
								activity.category = category;
								save(
									`activity:${activity.activity}`,
									{ activities: [{ activity: activity.activity, category }] },
									(saved) => {
										activity.category =
											saved.activities.find((item) => item.activity === activity.activity)
												?.category ?? null;
									}
								);
							}}
						>
							<Select.Trigger {id} class="w-full">
								{categories[activity.category ?? 'unassigned']()}
							</Select.Trigger>
							<Select.Content>
								{#each Object.entries(categories) as [value, label] (value)}
									<Select.Item {value} label={label()} />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{:else}
					<p class="text-sm text-muted-foreground">{m.settings_fiscal_no_activities()}</p>
				{/each}
			</div>
		</Section>
	</div>
{:else if loadError}
	<p class="text-sm text-destructive" role="alert">{loadError}</p>
{/if}
