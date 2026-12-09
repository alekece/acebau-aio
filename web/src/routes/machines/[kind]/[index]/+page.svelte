<script lang="ts">
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import Big from 'big.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { untrack } from 'svelte';
	import { SvelteMap } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { euros, exactly } from '#lib/format.js';
	import { Autosave, fresh, savesEnded } from '#lib/autosave.svelte.js';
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
	import MachineFields from '../../MachineFields.svelte';
	import {
		MACHINE_FIELDS,
		changesOf,
		figuresOf,
		lifetimeTones,
		machineResource,
		modelName,
		nozzleMillimetres,
		nozzleText,
		saveState,
		states,
		type Environment,
		type Machine,
		type MachinePatch,
		type MachineState,
		type Model
	} from '../../machines.js';
	import ModelFields from '../../ModelFields.svelte';
	import StateBadge from '../../StateBadge.svelte';

	type Kind = 'machines' | 'models' | 'environments';
	type ModelPatch = components['schemas']['MachineModelPatch'];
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

	const tabs: Record<Kind, () => string> = {
		machines: m.machines_tab_machines,
		models: m.machines_tab_models,
		environments: m.machines_tab_environments
	};

	// Each change is sent as soon as it is made, after the saves of the same item still in flight.
	const autosave = new Autosave(() => Promise.resolve());

	const kind = $derived(page.params.kind as Kind);
	const index = $derived(Number(page.params.index));
	// The item comes from the API, found by its identifier in the address; its fields are edited in place.
	let machine = $state<Machine>();
	let model = $state<Model>();
	let environment = $state<Environment>();
	// Each record's fields as last saved, by identifier, so a save sends only what changed since.
	const savedMachines = new SvelteMap<number, Required<MachinePatch>>();
	const savedModels = new SvelteMap<number, Required<ModelPatch>>();
	const savedEnvironments = new SvelteMap<number, Required<EnvironmentPatch>>();
	let loadError = $state<unknown>();
	let loads = 0;
	// How many saves the machine's figures depend on had ended when they were last read.
	let figuresRead = 0;
	// The machine's state picked last while its save is in flight; the badge shows it until the API answers.
	let pickedState = $state<MachineState>();
	let picks = 0;
	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');

	// The models and environments a machine can be of and run in, and the names its tables show.
	const models = new ApiList(() => ApiError.unwrap(api.GET('/api/machine-models')), ['models']);
	const environments = new ApiList(
		() => ApiError.unwrap(api.GET('/api/environments')),
		['environments']
	);
	const modelNames = $derived(new Map(models.items.map((item) => [item.id, modelName(item)])));
	const environmentNames = $derived(
		new Map(environments.items.map((item) => [item.id, item.name]))
	);

	// The machines of the model or in the environment the page shows.
	const attached = new ApiList(() => {
		const id = index;
		const query = kind === 'models' ? { machine_model: id } : { environment: id };

		return ApiError.unwrap(api.GET('/api/machines', { params: { query } }));
	}, ['machines']);
	/** What the attached machines show besides their nickname: their environment on a model, their model elsewhere. */
	const otherColumn = $derived(kind === 'models' ? 'environment' : 'model');
	const attachedView = new TableView(
		() => attached.items,
		{
			name: (item) => item.nickname,
			other: (item) => otherName(item),
			nozzle: {
				key: (item) => new Big(item.nozzle_diameter),
				text: (item) => [nozzleText(item), nozzleMillimetres(item).toString()]
			},
			state: (item) => states[item.state].label()
		},
		NESTED_PAGE_SIZE
	);

	// Once a save ends, by this page or one left since, reads again what it changed and the page shows without
	// editing it: the names and the attached machines.
	for (const list of [models, environments]) {
		$effect(() => {
			void savesEnded(list.kinds);
			untrack(() => void list.load().catch(() => {}));
		});
	}

	$effect(() => {
		void savesEnded(attached.kinds);
		untrack(() => {
			if (kind !== 'machines') void attached.load().catch(() => {});
		});
	});

	// Once a save of the machine, its model or its environment ends, reads its figures again; the fields being
	// edited are never replaced.
	$effect(() => {
		const saved = kind === 'machines' ? savedMachines.get(index) : undefined;

		if (!saved) return;

		const id = index;
		const ended = savesEnded([`machines/${id}`, ...figuresOf(saved)]);

		untrack(() => {
			if (ended === figuresRead) return;

			const load = loads;

			figuresRead = ended;
			fresh([`machines/${id}`], () => readMachine(id), figuresOf).then(
				(read) => load === loads && showFigures(read),
				() => {}
			);
		});
	});

	// Opening another item, and only that, starts the page again from what the API has.
	$effect(() => {
		const id = index;
		const shown = kind;

		untrack(() => open(shown, id));
	});

	/** Shows the item `id` of `shown`, once no save changing it is in flight, by this page or one left since. */
	function open(shown: Kind, id: number) {
		const load = ++loads;

		machine = undefined;
		model = undefined;
		environment = undefined;
		loadError = undefined;
		title = '';
		attached.items = [];
		attached.loaded = false;
		pickedState = undefined;

		/** Shows the item read, unless another page opened meanwhile. */
		function show<Item>(read: Promise<Item>, loaded: (item: Item) => void) {
			read.then(
				(item) => {
					if (load === loads) loaded(item);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
		}

		if (shown === 'machines') {
			show(
				fresh([`machines/${id}`], () => readMachine(id), figuresOf),
				(loaded) => {
					figuresRead = savesEnded([`machines/${id}`, ...figuresOf(loaded)]);
					savedMachines.set(id, fieldsOf<MachinePatch>(loaded, MACHINE_FIELDS));
					machine = loaded;
					title = loaded.nickname;
				}
			);
		} else if (shown === 'models') {
			const read = () =>
				ApiError.unwrap(api.GET('/api/machine-models/{id}', { params: { path: { id } } }));

			show(fresh([`models/${id}`], read), (loaded) => {
				savedModels.set(id, fieldsOf<ModelPatch>(loaded, MODEL_FIELDS));
				model = loaded;
				title = modelName(loaded);
			});
		} else if (shown === 'environments') {
			const read = () =>
				ApiError.unwrap(api.GET('/api/environments/{id}', { params: { path: { id } } }));

			show(fresh([`environments/${id}`], read), (loaded) => {
				savedEnvironments.set(id, fieldsOf<EnvironmentPatch>(loaded, ENVIRONMENT_FIELDS));
				environment = loaded;
				title = loaded.name;
			});
		}

		if (shown !== 'machines') void attached.load().catch(() => {});
	}

	function readMachine(id: number) {
		return ApiError.unwrap(api.GET('/api/machines/{id}', { params: { path: { id } } }));
	}

	function otherName(item: Machine) {
		return (
			(otherColumn === 'environment'
				? environmentNames.get(item.environment_id)
				: modelNames.get(item.machine_model_id)) ?? ''
		);
	}

	/** The `fields` of a record as read, which a change may hold. */
	function fieldsOf<Patch extends object>(
		record: Partial<Record<keyof Patch, unknown>>,
		fields: ReadonlyArray<keyof Patch>
	) {
		return Object.fromEntries(
			fields.map((field) => [field, record[field] ?? null])
		) as Required<Patch>;
	}

	/**
	 * The `fields` of `current` that differ from `saved`. A cleared `optional` field becomes null; another cleared
	 * field is sent empty, for the API to reject.
	 */
	function changes<Patch extends object>(
		current: Partial<Record<keyof Patch, unknown>>,
		saved: Required<Patch>,
		fields: ReadonlyArray<keyof Patch>,
		optional: ReadonlyArray<keyof Patch>
	) {
		const patch: Partial<Patch> = {};

		for (const field of fields) {
			const value = current[field] ?? (optional.includes(field) ? null : '');

			if (value !== (saved[field] ?? null)) patch[field] = value as Patch[typeof field];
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

		const body = changes(current, saved, MODEL_FIELDS, ['maintenance_cost']);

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

		const body = changes(current, saved, ENVIRONMENT_FIELDS, ['fixed_costs']);

		if (Object.keys(body).length === 0) return;

		const request = api.PATCH('/api/environments/{id}', {
			params: { path: { id: current.id } },
			body
		});

		title = (await ApiError.unwrap(request)).name;
		savedEnvironments.set(current.id, { ...saved, ...body });
	}

	/**
	 * Sends the fields of `current`, captured when the save was asked, that changed since the last save; the title
	 * then shows its nickname as saved, and the figures what the API calculated from them.
	 */
	async function saveMachine(current: Machine) {
		const saved = savedMachines.get(current.id);

		if (!saved) return;

		const body = changes(current, saved, MACHINE_FIELDS, ['additional_parts', 'purchase_date']);

		if (Object.keys(body).length === 0) return;

		const request = api.PATCH('/api/machines/{id}', { params: { path: { id: current.id } }, body });
		const updated = await ApiError.unwrap(request);

		savedMachines.set(current.id, { ...saved, ...body });
		showFigures(updated);
	}

	/**
	 * Shows the saved nickname and state and what the API calculated, unless the page shows another machine by now;
	 * the fields being edited keep what is typed in them.
	 */
	function showFigures(saved: Machine) {
		if (machine?.id !== saved.id) return;

		title = saved.nickname;
		machine.state = saved.state;
		machine.hourly_cost = saved.hourly_cost;
		machine.lifetime_used = saved.lifetime_used;
		machine.lifetime = saved.lifetime;
	}

	/**
	 * Shows the machine as the API saved it, unless the page shows another machine by now; its fields were saved
	 * before, as saves of a machine run in order.
	 */
	function showSaved(saved: Machine) {
		if (machine?.id !== saved.id) return;

		savedMachines.set(saved.id, fieldsOf<MachinePatch>(saved, MACHINE_FIELDS));
		machine = saved;
		title = saved.nickname;
	}

	/** Queues a save of the fields as they are when one is left, so later edits never join it. */
	function save() {
		let persist: (() => Promise<unknown>) | undefined;
		let resource: string | undefined;
		let changed: readonly string[] = [];

		if (kind === 'models' && model) {
			const current = $state.snapshot(model);

			persist = () => saveModel(current);
			resource = `/api/machine-models/${current.id}`;
			changed = changesOf('models', current.id);
		} else if (kind === 'environments' && environment) {
			const current = $state.snapshot(environment);

			persist = () => saveEnvironment(current);
			resource = `/api/environments/${current.id}`;
			changed = changesOf('environments', current.id);
		} else if (kind === 'machines' && machine) {
			const current = $state.snapshot(machine);

			persist = () => saveMachine(current);
			resource = machineResource(current.id);
			changed = changesOf('machines', current.id);
		}

		void autosave.save(persist, resource, changed);
	}

	/**
	 * Shows the machine's new state at once, then saves it, and only it, after the machine's saves in flight. Once the
	 * latest pick is answered, the badge shows the state as saved: the one picked, or the previous one if it failed.
	 */
	function changeState(shown: Machine, state: MachineState) {
		const id = shown.id;
		const pick = ++picks;

		pickedState = state;
		void autosave.save(
			async () => {
				try {
					showSaved(await saveState(id, state));
				} finally {
					if (pick === picks) pickedState = undefined;
				}
			},
			machineResource(id),
			changesOf('machines', id)
		);
	}

	/** Shows the attached machine's new state at once, then saves it; a failure lists them again as saved. */
	function changeAttachedState(item: Machine, state: MachineState) {
		const id = item.id;

		attached.saved({ ...item, state });
		void autosave.save(
			async () => {
				try {
					attached.saved(await saveState(id, state));
				} catch (error) {
					void attached.load().catch(() => {});
					throw error;
				}
			},
			machineResource(id),
			changesOf('machines', id)
		);
	}

	function machinePage(item: Machine) {
		return resolve('/machines/[kind]/[index]', { kind: 'machines', index: String(item.id) });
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
				<span>
					<StateBadge
						state={pickedState ?? machine.state}
						onchange={(state: MachineState) => machine && changeState(machine, state)}
					/>
				</span>
			</Figure>
			<!-- Figures are rounded for display only; the API calculates them exactly. -->
			<Figure
				label={m.machine_cost()}
				value={machine.hourly_cost === null
					? ''
					: `${exactly(euro, machine.hourly_cost)}${m.per_hour()}`}
			/>
			<Figure label={m.machine_lifetime()}>
				<div class="flex items-center gap-3">
					<Progress
						value={Math.min(Number(machine.lifetime_used ?? 1), 1) * 100}
						tone={lifetimeTones[machine.lifetime]}
						aria-label={m.machine_lifetime()}
					/>
					<span class="font-medium tabular-nums">
						{machine.lifetime_used === null ? '—' : exactly(percent, machine.lifetime_used)}
					</span>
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
				<MachineFields
					bind:machine
					models={models.items}
					environments={environments.items}
					full
					part="identity"
					onchange={save}
				/>
			</Section>
			<Section title={m.section_purchase()} padded>
				<MachineFields
					bind:machine
					models={models.items}
					environments={environments.items}
					full
					part="purchase"
					onchange={save}
				/>
			</Section>
			<Section title={m.section_usage()} padded>
				<MachineFields
					bind:machine
					models={models.items}
					environments={environments.items}
					full
					part="usage"
					onchange={save}
				/>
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
				{#if attached.items.length}<SearchInput bind:value={attachedView.search} />{/if}
			{/snippet}
			{#if !attached.loaded}
				<EmptyState icon={PrinterIcon} label={m.attached_loading()} />
			{:else if attached.items.length}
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
								column="other"
								label={otherColumn === 'environment' ? m.machine_environment() : m.machine_model()}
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
						{#each attachedView.rows as item (item.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openMachine(item)}
							>
								<Table.Cell>
									<RowLink href={machinePage(item)}>{item.nickname}</RowLink>
								</Table.Cell>
								<Table.Cell>{otherName(item)}</Table.Cell>
								<Table.Cell class="tabular-nums">{nozzleText(item)}</Table.Cell>
								<Table.Cell>
									<StateBadge
										state={item.state}
										onchange={(state: MachineState) => changeAttachedState(item, state)}
									/>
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
</main>
