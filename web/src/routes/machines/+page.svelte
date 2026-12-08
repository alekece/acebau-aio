<script lang="ts">
	import HouseIcon from '@lucide/svelte/icons/house';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import Big from 'big.js';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';

	import { api } from '#lib/api/client.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { euros } from '#lib/format.js';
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
	import {
		environments as exampleEnvironments,
		machines,
		modelName,
		models as exampleModels,
		states,
		type Machine
	} from './example.svelte.js';
	import MachineFields from './MachineFields.svelte';
	import ModelFields from './ModelFields.svelte';
	import StateBadge from './StateBadge.svelte';

	type Tab = 'machines' | 'models' | 'environments';
	type Environment = components['schemas']['EnvironmentRecord'];
	type EnvironmentInput = components['schemas']['Environment'];
	type Model = components['schemas']['ModelRecord'];
	type ModelInput = components['schemas']['Model'];

	/** Seconds in an hour: a model's lifetime is stored in seconds and shown in hours. */
	const HOUR = 3600;

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const number = new Intl.NumberFormat(getLocale());
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	const tab = new UrlTab<Tab>({
		machines: m.machines_tab_machines,
		models: m.machines_tab_models,
		environments: m.machines_tab_environments
	});
	// What the dialog creates: a new item from its essential fields, or a copy of an existing one.
	let creating = $state<{ kind: Tab; copy: boolean } | null>(null);
	let draft = $state<Machine | ModelInput | EnvironmentInput>(blank('machines'));
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => Promise<unknown>;
	} | null>(null);
	let deleting = $state(false);
	const models = new ApiList(() => ApiError.unwrap(api.GET('/api/models')));
	const environments = new ApiList(() => ApiError.unwrap(api.GET('/api/environments')));

	const views = {
		machines: new TableView(() => machines, {
			name: (machine) => machine.name,
			model: (machine) => machine.model,
			nozzle: {
				key: (machine) => new Big(machine.nozzle || 0),
				text: (machine) => [nozzleText(machine), machine.nozzle]
			},
			environment: (machine) => machine.environment,
			state: (machine) => states[machine.state].label()
		}),
		models: new TableView(() => models.items, {
			brand: (model) => model.brand,
			name: (model) => model.name,
			power: {
				key: (model) => new Big(model.power),
				text: (model) => [powerText(model), model.power]
			},
			lifetime: {
				key: (model) => new Big(model.lifetime),
				text: (model) => [lifetimeText(model), lifetimeHours(model).toString()]
			},
			machines: () => 0
		}),
		environments: new TableView(() => environments.items, {
			name: (environment) => environment.name,
			electricity: {
				key: (environment) => new Big(environment.electricity_price),
				text: (environment) => [electricityText(environment), environment.electricity_price]
			},
			utilization: {
				key: (environment) => new Big(environment.utilization),
				text: (environment) => [
					utilizationText(environment),
					new Big(environment.utilization).times(100).toString()
				]
			},
			fixedCosts: {
				key: (environment) => new Big(environment.fixed_costs),
				text: (environment) => [
					fixedCostsText(environment),
					monthlyFixedCosts(environment).toFixed(2)
				]
			},
			labourRate: {
				key: (environment) => new Big(environment.labour_rate),
				text: (environment) => [labourRateText(environment), environment.labour_rate]
			},
			machines: () => 0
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
				name: '',
				model: modelName(exampleModels[0]),
				environment: exampleEnvironments[0].name,
				state: 'available',
				price: '',
				nozzle: '0.4',
				purchased: '',
				printedHours: '0',
				cost: 0,
				lifetimeUsed: 0
			} satisfies Machine,
			// 25 000 h, in seconds.
			models: {
				brand: '',
				name: '',
				power: '',
				lifetime: '90000000',
				maintenance: '0'
			} satisfies ModelInput,
			environments: {
				name: '',
				electricity_price: '',
				utilization: '0.5',
				fixed_costs: '0',
				labour_rate: ''
			} satisfies EnvironmentInput
		}[kind];
	}

	/** The address of the item's own page, where all its fields are edited; one from the API is its identifier. */
	function pageOf(kind: Tab, item: Machine | Model | Environment) {
		const index = 'id' in item ? item.id : machines.indexOf(item);

		return resolve('/machines/[kind]/[index]', { kind, index: String(index) });
	}

	function open(kind: Tab, item: Machine | Model | Environment) {
		void goto(pageOf(kind, item));
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	onMount(() => {
		models
			.load()
			.catch(failed)
			.catch(() => {});
		environments
			.load()
			.catch(failed)
			.catch(() => {});
	});

	function startCreating(kind: Tab) {
		draft = blank(kind);
		creating = { kind, copy: false };
	}

	/** Prefills the dialog with the item's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(kind: Tab, item: Machine | Model | Environment) {
		const name = m.copy_of({ name: item.name });

		if (kind === 'models') {
			const { brand, power, lifetime, maintenance } = item as Model;

			draft = { brand, name, power, lifetime, maintenance };
		} else if (kind === 'environments') {
			const { electricity_price, utilization, fixed_costs, labour_rate } = item as Environment;

			draft = { name, electricity_price, utilization, fixed_costs, labour_rate };
		} else {
			draft = { ...(item as Machine), name };
		}

		creating = { kind, copy: true };
	}

	/** Creates the item, then opens it to fill in the rest. */
	async function create() {
		const kind = creating?.kind;
		const item = $state.snapshot(draft);

		if (kind === 'models') {
			const body = item as ModelInput;
			const created = await ApiError.unwrap(api.POST('/api/models', { body })).catch(failed);

			creating = null;
			open(kind, created);

			return;
		}

		if (kind === 'environments') {
			const body = item as EnvironmentInput;
			const created = await ApiError.unwrap(api.POST('/api/environments', { body })).catch(failed);

			creating = null;
			open(kind, created);

			return;
		}

		await new Promise((resolve) => setTimeout(resolve, 600));
		setTimeout(() => {
			machines.push(item as Machine);
			open('machines', machines[machines.length - 1]);
			creating = null;
		}, 500);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		await deletion?.remove();
	}

	function without<Item>(items: Item[], item: Item) {
		return async () => {
			await new Promise((resolve) => setTimeout(resolve, 800));
			items.splice(items.indexOf(item), 1);
		};
	}

	/** Deletes the model for good, then lists what remains. */
	function deleteModel(model: Model) {
		return async () => {
			const request = api.DELETE('/api/models/{id}', { params: { path: { id: model.id } } });

			await ApiError.unwrap(request).catch(failed);
			models.deleted(model.id);
			await models
				.load()
				.catch(failed)
				.catch(() => {});
		};
	}

	/** Deletes the environment for good, then lists what remains. */
	function deleteEnvironment(environment: Environment) {
		return async () => {
			const request = api.DELETE('/api/environments/{id}', {
				params: { path: { id: environment.id } }
			});

			await ApiError.unwrap(request).catch(failed);
			environments.deleted(environment.id);
			await environments
				.load()
				.catch(failed)
				.catch(() => {});
		};
	}

	/** A model's lifetime in hours, the unit it is shown in. */
	function lifetimeHours(model: Model) {
		return new Big(model.lifetime).div(HOUR);
	}

	/** An environment's fixed costs per month, the period they are shown for. */
	function monthlyFixedCosts(environment: Environment) {
		return new Big(environment.fixed_costs).div(12);
	}

	// Each value as its table shows it, rounded only for display; the search looks in these texts too.
	function nozzleText(machine: Machine) {
		return millimetre.format(Number(machine.nozzle));
	}

	function powerText(model: Model) {
		return m.model_power_value({ watts: number.format(Number(model.power)) });
	}

	function lifetimeText(model: Model) {
		return m.model_lifetime_value({ hours: number.format(lifetimeHours(model).toNumber()) });
	}

	function electricityText(environment: Environment) {
		return `${euro.format(Number(environment.electricity_price))}/kWh`;
	}

	function utilizationText(environment: Environment) {
		return percent.format(Number(environment.utilization));
	}

	function fixedCostsText(environment: Environment) {
		return `${euro.format(monthlyFixedCosts(environment).toNumber())}${m.per_month()}`;
	}

	function labourRateText(environment: Environment) {
		return `${euro.format(Number(environment.labour_rate))}${m.per_hour()}`;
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
						{#each views.machines.rows as machine (machine)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('machines', machine)}
							>
								<Table.Cell>
									<RowLink href={pageOf('machines', machine)}>{machine.name}</RowLink>
								</Table.Cell>
								<Table.Cell>{machine.model}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{nozzleText(machine)}
								</Table.Cell>
								<Table.Cell>{machine.environment}</Table.Cell>
								<Table.Cell>
									<StateBadge bind:machine={machines[machines.indexOf(machine)]} />
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('machines', machine)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: machine.name }),
												description: m.machine_delete_description(),
												remove: without(machines, machine)
											})}
									/>
								</Table.Cell>
							</Table.Row>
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
								column="power"
								label={m.model_power()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.models}
								column="lifetime"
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
								<Table.Cell class="text-right tabular-nums">0</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('models', model)}
										ondelete={() => {
											const attached: string[] = [];

											askDeletion({
												title: m.delete_title({ name: `${model.brand} ${model.name}` }),
												description: attached.length
													? m.model_delete_cascade_description()
													: m.model_delete_description(),
												alsoDeleted: attached,
												remove: deleteModel(model)
											});
										}}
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
								column="utilization"
								label={m.environment_utilization()}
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
									{utilizationText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{fixedCostsText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{labourRateText(environment)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">0</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('environments', environment)}
										ondelete={() => {
											const attached: string[] = [];

											askDeletion({
												title: m.delete_title({ name: environment.name }),
												description: attached.length
													? m.environment_delete_cascade_description()
													: m.environment_delete_description(),
												alsoDeleted: attached,
												remove: deleteEnvironment(environment)
											});
										}}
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

	{#if tab.current === 'machines'}
		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	{/if}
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
				<MachineFields bind:machine={draft as Machine} full={creating.copy} onchange={() => {}} />
			{:else if creating?.kind === 'models'}
				<ModelFields bind:model={draft as ModelInput} />
			{:else if creating?.kind === 'environments'}
				<EnvironmentFields bind:environment={draft as EnvironmentInput} />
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
