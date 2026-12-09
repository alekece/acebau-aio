<script lang="ts">
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import Big from 'big.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import { SvelteMap } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { euros } from '#lib/format.js';
	import { Autosave, settled } from '#lib/autosave.svelte.js';
	import Figure from '#lib/components/Figure.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Section from '#lib/components/Section.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { NESTED_PAGE_SIZE, TableView } from '#lib/table-view.svelte.js';

	import EnvironmentFields from '../../EnvironmentFields.svelte';
	import { lifetimeTone, machines, states, type Machine } from '../../example.svelte.js';
	import MachineFields from '../../MachineFields.svelte';
	import ModelFields from '../../ModelFields.svelte';
	import StateBadge from '../../StateBadge.svelte';

	type Kind = 'machines' | 'models' | 'environments';
	type Model = components['schemas']['MachineModelRecord'];
	type ModelPatch = components['schemas']['MachineModelPatch'];
	type Environment = components['schemas']['EnvironmentRecord'];
	type EnvironmentPatch = components['schemas']['EnvironmentPatch'];

	const MODEL_FIELDS: Array<keyof ModelPatch> = [
		'brand',
		'name',
		'power_consumption',
		'average_lifetime',
		'maintenance_cost'
	];
	const ENVIRONMENT_FIELDS: Array<keyof EnvironmentPatch> = [
		'name',
		'electricity_price',
		'usage',
		'fixed_costs',
		'labour_rate'
	];

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	const tabs: Record<Kind, () => string> = {
		machines: m.machines_tab_machines,
		models: m.machines_tab_models,
		environments: m.machines_tab_environments
	};

	// Each change is sent as soon as it is made; for machines, the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const kind = $derived(page.params.kind as Kind);
	const index = $derived(Number(page.params.index));
	const machine = $derived(kind === 'machines' ? machines[index] : undefined);
	// A model or an environment comes from the API, found by its identifier in the address.
	let model = $state<Model>();
	let environment = $state<Environment>();
	// Each model's and environment's fields as last saved, by identifier, so a save sends only what changed since.
	const savedModels = new SvelteMap<number, Model>();
	const savedEnvironments = new SvelteMap<number, Environment>();
	let loadError = $state<unknown>();
	let loads = 0;
	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');

	// No machine is stored in the API yet, so none is attached to a model or an environment.
	const attached: Machine[] = [];
	const attachedView = new TableView(
		() => attached,
		{
			name: (item) => item.name,
			environment: (item) => item.environment,
			nozzle: {
				key: (item) => new Big(item.nozzle || 0),
				text: (item) => [millimetre.format(Number(item.nozzle)), item.nozzle]
			},
			state: (item) => states[item.state].label()
		},
		NESTED_PAGE_SIZE
	);

	// A new page, even of another kind with the same index, starts from its saved name.
	$effect.pre(() => {
		void [kind, index];
		title = untrack(() => machine?.name ?? '');
	});

	$effect(() => {
		const id = index;
		const load = ++loads;

		model = undefined;
		environment = undefined;
		loadError = undefined;

		/**
		 * Shows the item once its saves still in flight, even from a page left since, have ended, unless another page
		 * opened meanwhile.
		 */
		function show<Item>(resource: string, read: () => Promise<Item>, loaded: (item: Item) => void) {
			settled(resource)
				.then(read)
				.then(
					(item) => {
						if (load === loads) loaded(item);
					},
					(error: unknown) => {
						if (load === loads) loadError = error;
					}
				);
		}

		if (kind === 'models') {
			const read = () =>
				ApiError.unwrap(api.GET('/api/machine-models/{id}', { params: { path: { id } } }));

			show(resourceOf(kind, id), read, (loaded) => {
				model = loaded;
				savedModels.set(id, loaded);
				title = modelName(loaded);
			});
		} else if (kind === 'environments') {
			const read = () =>
				ApiError.unwrap(api.GET('/api/environments/{id}', { params: { path: { id } } }));

			show(resourceOf(kind, id), read, (loaded) => {
				environment = loaded;
				savedEnvironments.set(id, loaded);
				title = loaded.name;
			});
		}
	});

	/** The API address of a model or an environment, which names its saves and loads across pages. */
	function resourceOf(kind: 'models' | 'environments', id: number) {
		const resource = kind === 'models' ? 'machine-models' : kind;

		return `/api/${resource}/${id}`;
	}

	function modelName(saved: Model) {
		return `${saved.brand} ${saved.name}`;
	}

	/**
	 * The `fields` of `current` that differ from `saved`. The cleared `optional` field becomes null; another cleared
	 * field is sent empty, for the API to reject.
	 */
	function changes<Patch>(
		current: Partial<Record<keyof Patch, string | null>>,
		saved: Partial<Record<keyof Patch, string | null>>,
		fields: Array<keyof Patch>,
		optional: keyof Patch
	) {
		const patch: Partial<Record<keyof Patch, string | null>> = {};

		for (const field of fields) {
			const value = current[field] ?? (field === optional ? null : '');

			if (value !== (saved[field] ?? null)) patch[field] = value;
		}

		return patch as Patch;
	}

	/**
	 * Sends the fields of `current`, captured when the save was asked, that changed since the last save; the title
	 * then shows the name as saved.
	 */
	async function saveModel(current: Model) {
		const saved = savedModels.get(current.id);

		if (!saved) return;

		const body = changes<ModelPatch>(current, saved, MODEL_FIELDS, 'maintenance_cost');

		if (Object.keys(body).length === 0) return;

		const request = api.PATCH('/api/machine-models/{id}', {
			params: { path: { id: current.id } },
			body
		});

		title = modelName(await ApiError.unwrap(request));
		savedModels.set(current.id, { ...saved, ...body });
	}

	/**
	 * Sends the fields of `current`, captured when the save was asked, that changed since the last save; the title
	 * then shows the name as saved.
	 */
	async function saveEnvironment(current: Environment) {
		const saved = savedEnvironments.get(current.id);

		if (!saved) return;

		const body = changes<EnvironmentPatch>(current, saved, ENVIRONMENT_FIELDS, 'fixed_costs');

		if (Object.keys(body).length === 0) return;

		const request = api.PATCH('/api/environments/{id}', {
			params: { path: { id: current.id } },
			body
		});

		title = (await ApiError.unwrap(request)).name;
		savedEnvironments.set(current.id, { ...saved, ...body });
	}

	/** Queues a save of the fields as they are when one is left, so later edits never join it. */
	function save() {
		let persist: (() => Promise<unknown>) | undefined;
		let resource: string | undefined;

		if (kind === 'models' && model) {
			const current = $state.snapshot(model);

			persist = () => saveModel(current);
			resource = resourceOf(kind, current.id);
		} else if (kind === 'environments' && environment) {
			const current = $state.snapshot(environment);

			persist = () => saveEnvironment(current);
			resource = resourceOf(kind, current.id);
		} else if (machine) {
			title = machine.name;
		}

		void autosave.save(persist, resource);
	}

	function machinePage(item: Machine) {
		return resolve('/machines/[kind]/[index]', {
			kind: 'machines',
			index: String(machines.indexOf(item))
		});
	}

	function openMachine(item: Machine) {
		void goto(machinePage(item));
	}
</script>

<svelte:head>
	<title>{title} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/machines')}>{m.machines_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if kind !== 'machines'}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Link href={`${resolve('/machines')}?tab=${kind}`}>
						{tabs[kind]()}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
			{/if}
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
	<SaveStatus {autosave} />
</header>

<main class="flex flex-col gap-8 p-6">
	<div class="flex flex-col gap-1">
		<div class="flex items-center gap-2">
			<h1 class="text-xl font-semibold tracking-tight">{title}</h1>
		</div>
		{#if autosave.status === 'failed'}
			<p class="text-sm text-destructive">
				{autosave.error ? ApiError.message(autosave.error) : m.autosave_failed_hint()}
			</p>
		{:else if loadError}
			<p class="text-sm text-destructive">{ApiError.message(loadError)}</p>
		{/if}
	</div>

	{#if machine}
		<section class="grid gap-3 sm:grid-cols-3">
			<Figure label={m.machine_state()}>
				<span><StateBadge bind:machine={machines[index]} onchange={save} /></span>
			</Figure>
			<Figure label={m.machine_cost()} value={`${euro.format(machine.cost)}${m.per_hour()}`} />
			<Figure label={m.machine_lifetime()}>
				<div class="flex items-center gap-3">
					<Progress
						value={Math.min(machine.lifetimeUsed, 1) * 100}
						tone={lifetimeTone(machine.lifetimeUsed)}
						aria-label={m.machine_lifetime()}
					/>
					<span class="font-medium tabular-nums">{percent.format(machine.lifetimeUsed)}</span>
				</div>
			</Figure>
		</section>
	{/if}

	<!-- A field saves when it is left or, for a choice, when it is picked. -->
	<!-- Cards share the line on a large screen and stack on a small one. -->
	<form
		class="grid gap-8 xl:grid-cols-2 {machine ? '2xl:grid-cols-3' : ''}"
		onchange={save}
		onsubmit={(event) => event.preventDefault()}
	>
		{#if kind === 'models' && model}
			<Section title={m.section_information()} padded>
				<ModelFields bind:model part="identity" />
			</Section>
			<Section title={m.section_characteristics()} padded>
				<ModelFields bind:model wide part="characteristics" />
			</Section>
		{:else if kind === 'machines' && machine}
			<Section title={m.section_information()} padded>
				<MachineFields bind:machine={machines[index]} full part="identity" onchange={save} />
			</Section>
			<Section title={m.section_purchase()} padded>
				<MachineFields bind:machine={machines[index]} full part="purchase" onchange={save} />
			</Section>
			<Section title={m.section_usage()} padded>
				<MachineFields bind:machine={machines[index]} full part="usage" onchange={save} />
			</Section>
		{:else if kind === 'environments' && environment}
			<div class="xl:col-span-2">
				<Section title={m.section_information()} padded>
					<EnvironmentFields bind:environment wide />
				</Section>
			</div>
		{/if}
	</form>

	{#if kind !== 'machines'}
		<Section title={m.environment_machines()}>
			{#snippet actions()}
				{#if attached.length}<SearchInput bind:value={attachedView.search} />{/if}
			{/snippet}
			{#if attached.length}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead
								view={attachedView}
								column="name"
								label={m.machine_name()}
								class="w-1/3"
							/>
							<SortableHead
								view={attachedView}
								column="environment"
								label={m.machine_environment()}
								class="w-1/3"
							/>
							<SortableHead
								view={attachedView}
								column="nozzle"
								label={m.machine_nozzle()}
								class="w-24"
							/>
							<SortableHead
								view={attachedView}
								column="state"
								label={m.machine_state()}
								class="w-44"
							/>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each attachedView.rows as item (item)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openMachine(item)}
							>
								<Table.Cell><RowLink href={machinePage(item)}>{item.name}</RowLink></Table.Cell>
								<Table.Cell>{item.environment}</Table.Cell>
								<Table.Cell class="tabular-nums">
									{millimetre.format(Number(item.nozzle))}
								</Table.Cell>
								<Table.Cell>
									<StateBadge bind:machine={machines[machines.indexOf(item)]} />
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={4} icon={PrinterIcon} label={m.attached_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={attachedView} />
			{:else}
				<EmptyState icon={PrinterIcon} label={m.attached_none()} />
			{/if}
		</Section>
	{/if}

	{#if kind === 'machines'}
		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	{/if}
</main>
