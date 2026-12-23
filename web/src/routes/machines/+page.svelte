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
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import { type Deletion } from '#lib/deletion.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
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
	import MachineLifetimeUsed from './MachineLifetimeUsed.svelte';
	import {
		hourlyCostText,
		lifetimeUsedText,
		machineHoursText,
		machineResource,
		modelName,
		nozzleMillimetres,
		nozzleText,
		patchMachine,
		SECONDS_PER_HOUR,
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
	import StateSelect from '#lib/components/StateSelect.svelte';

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
	const machines = new ApiList(() => ApiError.unwrap(api.GET('/api/machines')));
	const models = new ApiList(() =>
		ApiError.unwrap(api.GET('/api/machine-models')).then((page) => page.records)
	);
	const environments = new ApiList(() =>
		ApiError.unwrap(api.GET('/api/environments')).then((page) => page.records)
	);
	// What the dialog creates: a new item from its essential fields, or a copy of an existing one.
	let creating = $state<{ kind: Tab; copy: boolean } | null>(null);
	let draft = $state<MachineDraft | NewModel | NewEnvironment>(blank('machines'));
	const ready = $derived.by(() => {
		if ('nickname' in draft) {
			const machine = draft;

			if (
				!machine.nickname.trim() ||
				!machine.nozzle_diameter ||
				!machine.printed_time ||
				!machine.purchase_price
			)
				return false;

			return (
				models.items.some((model) => model.id === machine.machine_model_id) &&
				environments.items.some((environment) => environment.id === machine.environment_id)
			);
		}

		if ('brand' in draft)
			return Boolean(
				draft.brand.trim() && draft.name.trim() && draft.power_consumption && draft.average_lifetime
			);

		return Boolean(
			draft.name.trim() && draft.electricity_price && draft.usage && draft.labour_rate
		);
	});

	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => Promise<unknown>;
	} | null>(null);
	let deleting = $state(false);
	let confirmation = $state<Deletion>();
	let confirming = $state(false);
	// Saves each change of a machine after its saves still in flight, from any page.
	const machineSaves = new Autosave(() => Promise.resolve());

	const modelsById = $derived(new Map(models.items.map((model) => [model.id, model])));
	const environmentNames = $derived(
		new Map(environments.items.map((environment) => [environment.id, environment.name]))
	);

	const controls = $derived({
		machines: {
			columns: {
				model: m.machine_model(),
				state: m.state(),
				nozzle: m.machine_nozzle(),
				environment: m.machine_environment(),
				hourlyCost: m.machine_hourly_cost(),
				lifetimeUsed: m.machine_lifetime()
			},
			filters: { model: m.machine_model(), environment: m.machine_environment(), state: m.state() }
		},
		models: {
			columns: {
				name: m.model_name(),
				power_consumption: m.model_power(),
				average_lifetime: m.model_lifetime(),
				machines: m.environment_machines()
			},
			filters: { brand: m.model_brand() }
		},
		environments: {
			columns: {
				electricity: m.environment_electricity(),
				usage: m.environment_usage(),
				fixedCosts: m.environment_fixed_costs(),
				labourRate: m.environment_labour_rate(),
				machines: m.environment_machines()
			},
			filters: {}
		}
	});

	const views = {
		machines: new TableView(() => machines.items, {
			name: (machine) => machine.nickname,
			model: (machine) => machineModelName(machine),
			nozzle: {
				key: (machine) => new Big(machine.nozzle_diameter),
				text: (machine) => [nozzleText(machine), nozzleMillimetres(machine).toString()]
			},
			environment: (machine) => environmentNames.get(machine.environment_id) ?? '',
			state: (machine) => states[machine.state].label(),
			hourlyCost: {
				key: (machine) => new Big(machine.hourly_cost ?? -1),
				text: hourlyCostText
			},
			lifetimeUsed: {
				key: (machine) => new Big(machine.lifetime_used ?? -1),
				text: lifetimeUsedText
			}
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
				text: (model) => [machineHoursText(model.average_lifetime), lifetimeHours(model).toFixed()]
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
	for (const name of Object.keys(views) as Tab[]) {
		views[name].rememberHiddenColumns(
			name,
			untrack(() => Object.keys(controls[name].columns))
		);
	}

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
				printed_time: '0',
				state: 'available'
			} satisfies MachineDraft,
			models: {
				brand: '',
				name: '',
				power_consumption: '',
				average_lifetime: String(25000 * SECONDS_PER_HOUR),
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

	// Lists everything again in the background once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(() => void reload(machines, models, environments));
	});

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

		const body = item as NewMachine;
		const created = await ApiError.unwrap(api.POST('/api/machines', { body })).catch(failed);

		creating = null;
		open('machines', created);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	/** Opens the shared confirmation for `target`, which lists what it touches. */
	function confirmDeletion(target: Deletion) {
		confirmation = target;
		confirming = true;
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
			const request = api.DELETE('/api/machines/{machine_id}', {
				params: { path: { machine_id: machine.id } }
			});

			await ApiError.unwrap(request).catch(failed);
			machines.deleted(machine.id);
			await reload(machines, models, environments);
		};
	}

	/**
	 * The deletion of the model, its machines and print profiles moved to the replacement or deleted, then listing
	 * what remains.
	 */
	function modelDeletion(model: Model): Deletion {
		const path = { machine_model_id: model.id };

		return {
			title: m.delete_title({ name: modelName(model) }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/machine-models/{machine_model_id}/deletion-impact', { params: { path } })
				),
			replacements: async () => {
				const { records } = await ApiError.unwrap(api.GET('/api/machine-models'));

				return records
					.filter((other) => other.id !== model.id)
					.map((other) => ({ id: other.id, label: modelName(other) }));
			},
			action: async (replacementId) => {
				const query = { replacement_id: replacementId };

				await ApiError.unwrap(
					api.DELETE('/api/machine-models/{machine_model_id}', { params: { path, query } })
				);
				models.deleted(model.id);
				await reload(machines, models, environments);
			}
		};
	}

	/**
	 * The deletion of the environment, its machines and product versions moved to the replacement or deleted, then
	 * listing what remains.
	 */
	function environmentDeletion(environment: Environment): Deletion {
		const path = { environment_id: environment.id };

		return {
			title: m.delete_title({ name: environment.name }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/environments/{environment_id}/deletion-impact', { params: { path } })
				),
			replacements: async () => {
				const { records } = await ApiError.unwrap(api.GET('/api/environments'));

				return records
					.filter((other) => other.id !== environment.id)
					.map((other) => ({ id: other.id, label: other.name }));
			},
			action: async (replacementId) => {
				const query = { replacement_id: replacementId };

				await ApiError.unwrap(
					api.DELETE('/api/environments/{environment_id}', { params: { path, query } })
				);
				environments.deleted(environment.id);
				await reload(machines, models, environments);
			}
		};
	}

	/** Shows the state picked at once, then saves it after the saves of the machine still in flight. */
	function changeState(machine: Machine, state: MachineState) {
		machines.saved({ ...machine, state });
		void machineSaves.save(
			() => patchMachine(machine.id, { state }).catch(failed),
			machineResource(machine.id)
		);
	}

	function machineModelName(machine: Machine) {
		const model = modelsById.get(machine.machine_model_id);

		return model ? modelName(model) : '';
	}

	/** An environment's fixed costs per month, the period they are shown for. */
	function monthlyFixedCosts(environment: Environment) {
		return new Big(environment.fixed_costs ?? 0).div(12);
	}

	// Each value as its table shows it, rounded only for display; the search looks in these texts too.
	function powerText(model: Model) {
		return m.model_power_value({ watts: exactly(number, model.power_consumption) });
	}

	function lifetimeHours(model: Model) {
		return new Big(model.average_lifetime).div(SECONDS_PER_HOUR);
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

	let searchInput = $state<{ clear: () => void }>();

	function clear() {
		views[tab.current].resetFilters();
		searchInput?.clear();
	}
</script>

<svelte:head>
	<title>{m.machines_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader title={m.machines_title()} href={resolve('/machines')} {tab} />

<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List>
			<Tabs.Trigger value="machines">{m.machines_tab_machines()}</Tabs.Trigger>
			<Tabs.Trigger value="models">{m.machines_tab_models()}</Tabs.Trigger>
			<Tabs.Trigger value="environments">{m.machines_tab_environments()}</Tabs.Trigger>
		</Tabs.List>
		<div class="mt-2 flex flex-wrap items-center gap-2">
			<SearchInput bind:value={views[tab.current].search} bind:this={searchInput} />
			<ListControls view={views[tab.current]} {...controls[tab.current]} />
			<Button class="ml-auto" onclick={() => startCreating(tab.current)}>
				<PlusIcon />{addLabels[tab.current]()}
			</Button>
		</div>

		<Tabs.Content value="machines" class="mt-2">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.machines} column="name" label={m.machine_name()} />
							<SortableHead view={views.machines} column="model" label={m.machine_model()} />
							<SortableHead view={views.machines} column="state" label={m.state()} class="w-40" />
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
								column="hourlyCost"
								label={m.machine_hourly_cost()}
								end
							/>
							<SortableHead
								view={views.machines}
								column="lifetimeUsed"
								label={m.machine_lifetime()}
								end
							/>
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.machines.rows as machine (machine.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('machines', machine)}
							>
								<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
									<RowLink href={pageOf('machines', machine)}>{machine.nickname}</RowLink>
								</Table.Cell>
								{#if !views.machines.hidden.has('model')}
									<Table.Cell>
										{machineModelName(machine)}
									</Table.Cell>
								{/if}
								{#if !views.machines.hidden.has('state')}
									<Table.Cell>
										<StateSelect
											state={machine.state}
											{states}
											onchange={(state: MachineState) => changeState(machine, state)}
										/>
									</Table.Cell>
								{/if}
								{#if !views.machines.hidden.has('nozzle')}
									<Table.Cell class="text-right tabular-nums">
										{nozzleText(machine)}
									</Table.Cell>
								{/if}
								{#if !views.machines.hidden.has('environment')}
									<Table.Cell>
										{environmentNames.get(machine.environment_id)}
									</Table.Cell>
								{/if}
								{#if !views.machines.hidden.has('hourlyCost')}
									<Table.Cell class="text-right tabular-nums">
										{hourlyCostText(machine)}
									</Table.Cell>
								{/if}
								{#if !views.machines.hidden.has('lifetimeUsed')}
									<Table.Cell class="text-right tabular-nums">
										<MachineLifetimeUsed
											{machine}
											model={modelsById.get(machine.machine_model_id)}
										/>
									</Table.Cell>
								{/if}
								<Table.Cell class="row-actions">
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
							<EmptyRow
								columns={8 - views.machines.hidden.size}
								icon={PrinterIcon}
								label={m.attached_none()}
								filtered={Boolean(Object.keys(views.machines.filters).length)}
								onclear={machines.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="machines" view={views.machines} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="models" class="mt-2">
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
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.models.rows as model (model.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('models', model)}
							>
								<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
									<RowLink href={pageOf('models', model)}>{model.brand}</RowLink>
								</Table.Cell>
								{#if !views.models.hidden.has('name')}
									<Table.Cell class="font-medium">
										{model.name}
									</Table.Cell>
								{/if}
								{#if !views.models.hidden.has('power_consumption')}
									<Table.Cell class="text-right tabular-nums">
										{powerText(model)}
									</Table.Cell>
								{/if}
								{#if !views.models.hidden.has('average_lifetime')}
									<Table.Cell class="text-right tabular-nums">
										{machineHoursText(model.average_lifetime)}
									</Table.Cell>
								{/if}
								{#if !views.models.hidden.has('machines')}
									<Table.Cell class="text-right tabular-nums">
										{machineCount('machine_model_id', model.id) ?? '—'}
									</Table.Cell>
								{/if}
								<Table.Cell class="row-actions">
									<RowMenu
										onduplicate={() => startDuplicating('models', model)}
										ondelete={() => confirmDeletion(modelDeletion(model))}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={6 - views.models.hidden.size}
								icon={PrinterIcon}
								label={m.model_none()}
								filtered={Boolean(Object.keys(views.models.filters).length)}
								onclear={models.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="models" view={views.models} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="environments" class="mt-2">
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
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.environments.rows as environment (environment.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && open('environments', environment)}
							>
								<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
									<RowLink href={pageOf('environments', environment)}>{environment.name}</RowLink>
								</Table.Cell>
								{#if !views.environments.hidden.has('electricity')}
									<Table.Cell class="text-right tabular-nums">
										{electricityText(environment)}
									</Table.Cell>
								{/if}
								{#if !views.environments.hidden.has('usage')}
									<Table.Cell class="text-right tabular-nums">
										{usageText(environment)}
									</Table.Cell>
								{/if}
								{#if !views.environments.hidden.has('fixedCosts')}
									<Table.Cell class="text-right tabular-nums">
										{fixedCostsText(environment)}
									</Table.Cell>
								{/if}
								{#if !views.environments.hidden.has('labourRate')}
									<Table.Cell class="text-right tabular-nums">
										{labourRateText(environment)}
									</Table.Cell>
								{/if}
								{#if !views.environments.hidden.has('machines')}
									<Table.Cell class="text-right tabular-nums">
										{machineCount('environment_id', environment.id) ?? '—'}
									</Table.Cell>
								{/if}
								<Table.Cell class="row-actions">
									<RowMenu
										onduplicate={() => startDuplicating('environments', environment)}
										ondelete={() => confirmDeletion(environmentDeletion(environment))}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={7 - views.environments.hidden.size}
								icon={HouseIcon}
								label={m.environment_none()}
								onclear={environments.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="environments" view={views.environments} />
			</div>
		</Tabs.Content>
	</Tabs.Root>
</div>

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
		<Dialog.Body>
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
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create} disabled={!ready}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

{#if confirmation}
	<DeletionDialog bind:open={confirming} {...confirmation} />
{/if}

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
