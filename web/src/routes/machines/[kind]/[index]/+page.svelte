<script lang="ts">
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import { SvelteMap } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { euros } from '#lib/format.js';
	import { Autosave } from '#lib/autosave.svelte.js';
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
	import {
		lifetimeTone,
		machines,
		modelName,
		models,
		states,
		type Machine
	} from '../../example.svelte.js';
	import MachineFields from '../../MachineFields.svelte';
	import ModelFields from '../../ModelFields.svelte';
	import StateBadge from '../../StateBadge.svelte';

	type Kind = 'machines' | 'models' | 'environments';
	type Environment = components['schemas']['EnvironmentRecord'];
	type EnvironmentPatch = components['schemas']['EnvironmentPatch'];
	type EnvironmentField = Exclude<keyof EnvironmentPatch, 'fixed_costs'>;

	const ENVIRONMENT_FIELDS: EnvironmentField[] = [
		'name',
		'electricity_price',
		'utilization',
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

	// Each change is sent as soon as it is made; for machines and models, the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const kind = $derived(page.params.kind as Kind);
	const index = $derived(Number(page.params.index));
	const machine = $derived(kind === 'machines' ? machines[index] : undefined);
	const model = $derived(kind === 'models' ? models[index] : undefined);
	// An environment comes from the API, found by its identifier in the address.
	let environment = $state<Environment>();
	// Each environment's fields as last saved, by identifier, so a save sends only what changed since.
	const savedEnvironments = new SvelteMap<number, Environment>();
	let loadError = $state<unknown>();
	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');

	// Found by the saved name, which machines refer to.
	const attached = $derived(model ? machines.filter((item) => item.model === title) : []);
	const attachedView = new TableView(
		() => attached,
		{
			name: (item) => item.name,
			environment: (item) => item.environment,
			nozzle: (item) => Number(item.nozzle),
			state: (item) => states[item.state].label()
		},
		NESTED_PAGE_SIZE
	);

	// A new page, even of another kind with the same index, starts from its saved name.
	$effect.pre(() => {
		void [kind, index];
		title = untrack(currentName);
	});

	$effect(() => {
		if (kind !== 'environments') return;

		const id = index;

		environment = undefined;
		loadError = undefined;
		ApiError.unwrap(api.GET('/api/environments/{id}', { params: { path: { id } } })).then(
			(loaded) => {
				if (id !== index) return;

				environment = loaded;
				savedEnvironments.set(id, loaded);
				title = loaded.name;
			},
			(error: unknown) => {
				if (id === index) loadError = error;
			}
		);
	});

	function currentName() {
		return machine?.name ?? (model ? modelName(model) : undefined) ?? '';
	}

	/**
	 * The fields of `current` that differ from `saved`. Cleared fixed costs become null; another cleared field is
	 * sent empty, for the API to reject.
	 */
	function environmentChanges(current: Environment, saved: Environment) {
		const patch: EnvironmentPatch = {};

		for (const field of ENVIRONMENT_FIELDS) {
			const value = current[field] ?? '';

			if (value !== saved[field]) patch[field] = value;
		}

		const fixedCosts = current.fixed_costs ?? null;

		if (fixedCosts !== saved.fixed_costs) patch.fixed_costs = fixedCosts;

		return patch;
	}

	/**
	 * Sends the fields of `current`, captured when the save was asked, that changed since the last save; the title
	 * then shows the name as saved.
	 */
	async function saveEnvironment(current: Environment) {
		const saved = savedEnvironments.get(current.id);

		if (!saved) return;

		const body = environmentChanges(current, saved);

		if (Object.keys(body).length === 0) return;

		const request = api.PATCH('/api/environments/{id}', {
			params: { path: { id: current.id } },
			body
		});

		title = (await ApiError.unwrap(request)).name;
		savedEnvironments.set(current.id, { ...saved, ...body });
	}

	/** A renamed model keeps its machines, which refer to it by name. */
	function save() {
		let persist: (() => Promise<unknown>) | undefined;

		if (kind === 'environments' && environment) {
			const current = $state.snapshot(environment);

			persist = () => saveEnvironment(current);
		}

		if (kind !== 'environments') {
			const name = currentName();

			for (const item of attached) item.model = name;
			title = name;
		}

		void autosave.save(persist);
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
				<ModelFields bind:model={models[index]} full part="identity" />
			</Section>
			<Section title={m.section_characteristics()} padded>
				<ModelFields bind:model={models[index]} full wide part="characteristics" />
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

	{#if model || kind === 'environments'}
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

	{#if kind !== 'environments'}
		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	{/if}
</main>
