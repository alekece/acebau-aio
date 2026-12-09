<script lang="ts">
	import HouseIcon from '@lucide/svelte/icons/house';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';

	import { api } from '#lib/api/client.js';
	import { Autosave, savesEnded } from '#lib/autosave.svelte.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { euros, exactly } from '#lib/format.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import EnvironmentFields from './EnvironmentFields.svelte';
	import MachineFields from './MachineFields.svelte';
	import {
		changesOf,
		machineResource,
		modelName,
		nozzleMillimetres,
		nozzleText,
		saveState,
		states,
		type Environment,
		type Machine,
		type MachineDraft,
		type MachineState,
		type Model,
		type NewMachine,
		newMachine
	} from './machines.js';
	import ModelFields from './ModelFields.svelte';
	import StateBadge from './StateBadge.svelte';

	type Tab = 'machines' | 'models' | 'environments';
	type NewEnvironment = components['schemas']['Environment'];
	type NewModel = components['schemas']['MachineModel'];

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const number = new Intl.NumberFormat(getLocale());

	const tab = new UrlTab<Tab>({
		machines: m.machines_tab_machines,
		models: m.machines_tab_models,
		environments: m.machines_tab_environments
	});
	const machines = new ApiList(() => ApiError.unwrap(api.GET('/api/machines')), ['machines']);
	const models = new ApiList(() => ApiError.unwrap(api.GET('/api/machine-models')), ['models']);
	const environments = new ApiList(
		() => ApiError.unwrap(api.GET('/api/environments')),
		['environments']
	);
	// What the dialog creates: a new item from its essential fields, or a copy of an existing one.
	let creating = $state<{ kind: Tab; copy: boolean } | null>(null);
	let draft = $state<MachineDraft | NewModel | NewEnvironment>(blank('machines'));
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => Promise<unknown>;
	} | null>(null);
	let deleting = $state(false);
	// Each confirmation asked for, and each closing, starts a new session: what an older one finishes late is dropped.
	let deletionSession = 0;
	// Saves each state change after the saves of its machine still in flight, from any page.
	const stateSaves = new Autosave(() => Promise.resolve());

	const modelNames = $derived(new Map(models.items.map((model) => [model.id, modelName(model)])));
	const environmentNames = $derived(
		new Map(environments.items.map((environment) => [environment.id, environment.name]))
	);

	const views = {
		machines: new TableView(() => machines.items, {
			name: (machine) => machine.nickname,
			model: (machine) => modelNames.get(machine.machine_model_id) ?? '',
			nozzle: {
				key: (machine) => new Big(machine.nozzle_diameter),
				text: (machine) => [nozzleText(machine), nozzleMillimetres(machine).toString()]
			},
			environment: (machine) => environmentNames.get(machine.environment_id) ?? '',
			state: (machine) => states[machine.state].label()
		}),
		models: new TableView(() => models.items, {
			brand: (model) => model.brand,
			name: (model) => model.name,
			power_consumption: {
				key: (model) => new Big(model.power_consumption),
				text: (model) => [powerText(model), model.power_consumption]
			},
			average_lifetime: {
				key: (model) => new Big(model.average_lifetime),
				text: (model) => [lifetimeText(model), model.average_lifetime]
			},
			machines: {
				key: (model) => machineCount('machine_model_id', model.id) ?? -1,
				text: (model) => String(machineCount('machine_model_id', model.id) ?? '')
			}
		}),
		environments: new TableView(() => environments.items, {
			name: (environment) => environment.name,
			electricity: {
				key: (environment) => new Big(environment.electricity_price),
				text: (environment) => [electricityText(environment), environment.electricity_price]
			},
			usage: {
				key: (environment) => new Big(environment.usage),
				text: (environment) => [
					usageText(environment),
					new Big(environment.usage).times(100).toString()
				]
			},
			fixedCosts: {
				key: (environment) => new Big(environment.fixed_costs ?? 0),
				text: (environment) => [
					fixedCostsText(environment),
					monthlyFixedCosts(environment).toFixed(2)
				]
			},
			labourRate: {
				key: (environment) => new Big(environment.labour_rate),
				text: (environment) => [labourRateText(environment), environment.labour_rate]
			},
			machines: {
				key: (environment) => machineCount('environment_id', environment.id) ?? -1,
				text: (environment) => String(machineCount('environment_id', environment.id) ?? '')
			}
		})
	};

	const addLabels: Record<Tab, () => string> = {
		machines: m.machines_add,
		models: m.model_add,
		environments: m.environment_add
	};

	function blank(kind: Tab) {
		return {
			machines: {
				nickname: '',
				machine_model_id: models.items[0]?.id,
				environment_id: environments.items[0]?.id,
				purchase_price: '',
				additional_parts: '0',
				nozzle_diameter: '400',
				purchase_date: null,
				printed_time: '0'
			} satisfies MachineDraft,
			models: {
				brand: '',
				name: '',
				power_consumption: '',
				average_lifetime: '25000',
				maintenance_cost: '0'
			} satisfies NewModel,
			environments: {
				name: '',
				electricity_price: '',
				usage: '0.5',
				fixed_costs: '0',
				labour_rate: ''
			} satisfies NewEnvironment
		}[kind];
	}

	/** The address of the item's own page, where all its fields are edited, found by its identifier. */
	function pageOf(kind: Tab, item: Machine | Model | Environment) {
		return resolve('/machines/[kind]/[index]', { kind, index: String(item.id) });
	}

	function open(kind: Tab, item: Machine | Model | Environment) {
		void goto(pageOf(kind, item));
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	// Lists each kind again once a save of it ends, by this page or one left since, so no list shows values older
	// than a save.
	for (const list of [machines, models, environments]) {
		$effect(() => {
			void savesEnded(list.kinds);
			untrack(() => void reload(list));
		});
	}

	function startCreating(kind: Tab) {
		draft = blank(kind);
		creating = { kind, copy: false };
	}

	/** Prefills the dialog with the item's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(kind: Tab, item: Machine | Model | Environment) {
		const name = m.copy_of({ name: 'nickname' in item ? item.nickname : item.name });

		if (kind === 'models') {
			const { brand, power_consumption, average_lifetime, maintenance_cost } = item as Model;

			draft = { brand, name, power_consumption, average_lifetime, maintenance_cost };
		} else if (kind === 'environments') {
			const { electricity_price, usage, fixed_costs, labour_rate } = item as Environment;

			draft = { name, electricity_price, usage, fixed_costs, labour_rate };
		} else {
			draft = { ...newMachine(item as Machine), nickname: name };
		}

		creating = { kind, copy: true };
	}

	/** Creates the item, then opens it to fill in the rest. */
	async function create() {
		const kind = creating?.kind;
		const item = $state.snapshot(draft);

		if (kind === 'models') {
			const body = item as NewModel;
			const created = await ApiError.unwrap(api.POST('/api/machine-models', { body })).catch(
				failed
			);

			creating = null;
			open(kind, created);

			return;
		}

		if (kind === 'environments') {
			const body = item as NewEnvironment;
			const created = await ApiError.unwrap(api.POST('/api/environments', { body })).catch(failed);

			creating = null;
			open(kind, created);

			return;
		}

		// A model or an environment left unpicked is missing from the body, which the API rejects.
		const body = item as NewMachine;
		const created = await ApiError.unwrap(api.POST('/api/machines', { body })).catch(failed);

		creating = null;
		open('machines', created);
	}

	$effect(() => {
		if (!deleting) deletionSession++;
	});

	/** Asks to confirm `target`, in a new session. */
	function askDeletion(target: NonNullable<typeof deletion>) {
		deletionSession++;
		showDeletion(target);
	}

	function showDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		await deletion?.remove();
	}

	/** How many machines are listed of a model or in an environment; unknown until the machines are listed. */
	function machineCount(field: 'machine_model_id' | 'environment_id', id: number) {
		if (!machines.loaded) return undefined;

		return machines.items.filter((machine) => machine[field] === id).length;
	}

	/** Lists again, showing why a list failed without failing the action that asked for it. */
	function reload(...lists: { load: () => Promise<void> }[]) {
		return Promise.all(
			lists.map((list) =>
				list
					.load()
					.catch(failed)
					.catch(() => {})
			)
		);
	}

	/** Deletes the machine for good, then lists what remains. */
	function deleteMachine(machine: Machine) {
		return async () => {
			const request = api.DELETE('/api/machines/{id}', { params: { path: { id: machine.id } } });

			await ApiError.unwrap(request).catch(failed);
			machines.deleted(machine.id);
			await reload(machines);
		};
	}

	/**
	 * Deletes the model for good with the machines listed, which the API checks are still all of its machines; then
	 * lists what remains.
	 */
	async function deleteModel(model: Model, attached: Machine[]) {
		const request = api.DELETE('/api/machine-models/{id}', {
			params: { path: { id: model.id } },
			body: { machines: attached.map((machine) => machine.id) }
		});

		await ApiError.unwrap(request);
		models.deleted(model.id);
		for (const machine of attached) machines.deleted(machine.id);
		await reload(models, machines);
	}

	/**
	 * Deletes the environment for good with the machines listed, which the API checks are still all of its machines;
	 * then lists what remains.
	 */
	async function deleteEnvironment(environment: Environment, attached: Machine[]) {
		const request = api.DELETE('/api/environments/{id}', {
			params: { path: { id: environment.id } },
			body: { machines: attached.map((machine) => machine.id) }
		});

		await ApiError.unwrap(request);
		environments.deleted(environment.id);
		for (const machine of attached) machines.deleted(machine.id);
		await reload(environments, machines);
	}

	/**
	 * Asks to delete a model or an environment, listing the machines deleted with it as the API has them now. When
	 * they have changed by the time it is confirmed, nothing is deleted and the confirmation lists them again. Each
	 * step belongs to `session`: once that confirmation is closed or another asked for, nothing more is shown.
	 */
	async function askCascadeDeletion(
		filter: { machine_model: number } | { environment: number },
		ask: (attached: Machine[]) => Omit<NonNullable<typeof deletion>, 'remove'>,
		deleteWith: (attached: Machine[]) => Promise<void>,
		session = ++deletionSession
	) {
		const request = api.GET('/api/machines', { params: { query: filter } });
		const attached = await ApiError.unwrap(request).catch(failed);

		if (session !== deletionSession) return;

		showDeletion({
			...ask(attached),
			remove: () =>
				deleteWith(attached).catch(async (error: unknown) => {
					if (
						error instanceof ApiError &&
						error.code === 'attachments_changed' &&
						session === deletionSession
					) {
						void reload(machines);
						await askCascadeDeletion(filter, ask, deleteWith, session).catch(() => {});
					}

					failed(error);
				})
		});
	}

	/** Shows the state picked at once, then saves it after the saves of the machine still in flight. */
	function changeState(machine: Machine, state: MachineState) {
		const id = machine.id;

		machines.saved({ ...machine, state });
		void stateSaves.save(
			async () => {
				try {
					machines.saved(await saveState(id, state));
				} catch (error) {
					void reload(machines);
					failed(error);
				}
			},
			machineResource(id),
			changesOf('machines', id)
		);
	}

	/** An environment's fixed costs per month, the period they are shown for. */
	function monthlyFixedCosts(environment: Environment) {
		return new Big(environment.fixed_costs ?? 0).div(12);
	}

	// Each value as its table shows it, rounded only for display; the search looks in these texts too.
	function powerText(model: Model) {
		return m.model_power_value({ watts: exactly(number, model.power_consumption) });
	}

	function lifetimeText(model: Model) {
		return m.model_lifetime_value({ hours: exactly(number, model.average_lifetime) });
	}

	function electricityText(environment: Environment) {
		return `${exactly(euro, environment.electricity_price)}/kWh`;
	}

	function usageText(environment: Environment) {
		return exactly(percent, environment.usage);
	}

	function fixedCostsText(environment: Environment) {
		return `${exactly(euro, monthlyFixedCosts(environment))}${m.per_month()}`;
	}

	function labourRateText(environment: Environment) {
		return `${exactly(euro, environment.labour_rate)}${m.per_hour()}`;
	}
</script>

<svelte:head>
	<title>{m.machines_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader title={m.machines_title()} href={resolve('/machines')} {tab} />

<main class="flex flex-col gap-4 p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<div class="flex items-center justify-between gap-4">
			<Tabs.List>
				<Tabs.Trigger value="machines">{m.machines_tab_machines()}</Tabs.Trigger>
				<Tabs.Trigger value="models">{m.machines_tab_models()}</Tabs.Trigger>
				<Tabs.Trigger value="environments">{m.machines_tab_environments()}</Tabs.Trigger>
			</Tabs.List>
			<div class="flex items-center gap-2">
				<SearchInput bind:value={views[tab.current].search} />
				<Button onclick={() => startCreating(tab.current)}>
					<PlusIcon />{addLabels[tab.current]()}
				</Button>
			</div>
		</div>

		<Tabs.Content value="machines" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.machines} column="name" label={m.machine_name()} />
							<SortableHead view={views.machines} column="model" label={m.machine_model()} />
							<SortableHead
								view={views.machines}
								column="nozzle"
								label={m.machine_nozzle()}
								class="w-24"
								end
							/>
							<SortableHead
								view={views.machines}
								column="environment"
								label={m.machine_environment()}
							/>
							<SortableHead
								view={views.machines}
								column="state"
								label={m.machine_state()}
								class="w-40"
							/>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.machines.rows as machine (machine.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('machines', machine)}
							>
								<Table.Cell>
									<RowLink href={pageOf('machines', machine)}>{machine.nickname}</RowLink>
								</Table.Cell>
								<Table.Cell>{modelNames.get(machine.machine_model_id)}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{nozzleText(machine)}
								</Table.Cell>
								<Table.Cell>{environmentNames.get(machine.environment_id)}</Table.Cell>
								<Table.Cell>
									<StateBadge
										state={machine.state}
										onchange={(state: MachineState) => changeState(machine, state)}
									/>
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('machines', machine)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: machine.nickname }),
												description: m.machine_delete_description(),
												remove: deleteMachine(machine)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={6} icon={PrinterIcon} label={m.attached_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.machines} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="models" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.models} column="brand" label={m.model_brand()} />
							<SortableHead view={views.models} column="name" label={m.model_name()} />
							<SortableHead
								view={views.models}
								column="power_consumption"
								label={m.model_power()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.models}
								column="average_lifetime"
								label={m.model_lifetime()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.models}
								column="machines"
								label={m.environment_machines()}
								class="w-28"
								end
							/>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.models.rows as model (model.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('models', model)}
							>
								<Table.Cell>
									<RowLink href={pageOf('models', model)}>{model.brand}</RowLink>
								</Table.Cell>
								<Table.Cell class="font-medium">{model.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{powerText(model)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{lifetimeText(model)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machineCount('machine_model_id', model.id) ?? '—'}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('models', model)}
										ondelete={() =>
											askCascadeDeletion(
												{ machine_model: model.id },
												(attached) => ({
													title: m.delete_title({ name: modelName(model) }),
													description: attached.length
														? m.model_delete_cascade_description()
														: m.model_delete_description(),
													alsoDeleted: attached.map((machine) => machine.nickname)
												}),
												(attached) => deleteModel(model, attached)
											)}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={6} icon={PrinterIcon} label={m.model_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.models} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="environments" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.environments} column="name" label={m.environment_name()} />
							<SortableHead
								view={views.environments}
								column="electricity"
								label={m.environment_electricity()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.environments}
								column="usage"
								label={m.environment_usage()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.environments}
								column="fixedCosts"
								label={m.environment_fixed_costs()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.environments}
								column="labourRate"
								label={m.environment_labour_rate()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.environments}
								column="machines"
								label={m.environment_machines()}
								class="w-28"
								end
							/>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.environments.rows as environment (environment.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && open('environments', environment)}
							>
								<Table.Cell>
									<RowLink href={pageOf('environments', environment)}>{environment.name}</RowLink>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{electricityText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{usageText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{fixedCostsText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{labourRateText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machineCount('environment_id', environment.id) ?? '—'}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('environments', environment)}
										ondelete={() =>
											askCascadeDeletion(
												{ environment: environment.id },
												(attached) => ({
													title: m.delete_title({ name: environment.name }),
													description: attached.length
														? m.environment_delete_cascade_description()
														: m.environment_delete_description(),
													alsoDeleted: attached.map((machine) => machine.nickname)
												}),
												(attached) => deleteEnvironment(environment, attached)
											)}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={7} icon={HouseIcon} label={m.environment_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.environments} />
			</div>
		</Tabs.Content>
	</Tabs.Root>
</main>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>
				{#if creating?.copy}{m.duplicate()}{:else if creating}{addLabels[creating.kind]()}{/if}
			</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#if creating?.kind === 'machines'}
				<MachineFields
					bind:machine={draft as MachineDraft}
					models={models.items}
					environments={environments.items}
					full={creating.copy}
					onchange={() => {}}
				/>
			{:else if creating?.kind === 'models'}
				<ModelFields bind:model={draft as NewModel} />
			{:else if creating?.kind === 'environments'}
				<EnvironmentFields bind:environment={draft as NewEnvironment} />
			{/if}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
