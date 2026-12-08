<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import EnvironmentFields from './EnvironmentFields.svelte';
	import {
		environments,
		machines,
		machinesIn,
		machinesOf,
		modelName,
		models,
		states,
		type Environment,
		type Machine,
		type Model,
		type State
	} from './example.svelte.js';
	import MachineFields from './MachineFields.svelte';
	import ModelFields from './ModelFields.svelte';

	type Tab = 'machines' | 'models' | 'environments';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const number = new Intl.NumberFormat(getLocale());
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	let tab = $state<Tab>((page.url.searchParams.get('tab') as Tab | null) ?? 'machines');
	let creating = $state<Tab | null>(null);
	let deletion = $state<{
		title: string;
		description: string;
		done: string;
		alsoDeleted?: string[];
		remove: () => void;
	} | null>(null);
	let deleting = $state(false);
	let drafts = $state(newDrafts());

	const views = {
		machines: new TableView(() => machines, {
			name: (machine) => machine.name,
			model: (machine) => machine.model,
			nozzle: (machine) => Number(machine.nozzle),
			environment: (machine) => machine.environment,
			state: (machine) => states[machine.state].label()
		}),
		models: new TableView(() => models, {
			brand: (model) => model.brand,
			name: (model) => model.name,
			power: (model) => Number(model.power),
			lifetime: (model) => Number(model.lifetime),
			machines: (model) => machinesOf(model).length
		}),
		environments: new TableView(() => environments, {
			name: (environment) => environment.name,
			electricity: (environment) => Number(environment.electricity),
			utilization: (environment) => Number(environment.utilization),
			fixedCosts: (environment) => Number(environment.fixedCosts ?? 0),
			labourRate: (environment) => Number(environment.labourRate),
			machines: (environment) => machinesIn(environment).length
		})
	};

	const addLabels: Record<Tab, () => string> = {
		machines: m.machines_add,
		models: m.model_add,
		environments: m.environment_add
	};

	function newDrafts() {
		return {
			machines: {
				name: '',
				model: 'Bambu Lab P1S',
				environment: 'Atelier maison',
				state: 'available',
				price: undefined as string | undefined,
				nozzle: '0.4',
				purchased: '',
				printedHours: '0',
				cost: 0,
				lifetimeUsed: 0
			},
			models: { brand: '', name: '', power: undefined as string | undefined, lifetime: '25000' },
			environments: {
				name: '',
				electricity: undefined as string | undefined,
				utilization: '50',
				labourRate: undefined as string | undefined
			}
		};
	}

	/** Opens the item's own page, where all its fields are edited. */
	function open(kind: Tab, item: Machine | Model | Environment) {
		const index = { machines, models, environments }[kind].indexOf(item as never);

		void goto(resolve('/machines/[kind]/[index]', { kind, index: String(index) }));
	}

	function changeState(machine: Machine, state: State) {
		machine.state = state;
		toast.success(m.machine_state_changed({ name: machine.name, state: states[state].label() }));
	}

	/** Creates the item with its essential fields, then opens it to fill in the rest. */
	async function create() {
		const kind = creating;

		await new Promise((resolve) => setTimeout(resolve, 600));
		setTimeout(() => {
			if (kind === 'machines') {
				const machine = { ...drafts.machines, price: drafts.machines.price ?? '0' } as Machine;

				machines.push(machine);
				open('machines', machines[machines.length - 1]);
			} else if (kind === 'models') {
				models.push({ ...drafts.models, power: drafts.models.power ?? '0' });
				open('models', models[models.length - 1]);
			} else if (kind === 'environments') {
				environments.push({
					...drafts.environments,
					electricity: drafts.environments.electricity ?? '0',
					labourRate: drafts.environments.labourRate ?? '0'
				});
				open('environments', environments[environments.length - 1]);
			}

			creating = null;
			drafts = newDrafts();
		}, 500);
	}

	function duplicateMachine(machine: Machine) {
		const name = m.copy_of({ name: machine.name });

		machines.push({ ...machine, name });
		toast.success(m.duplicated({ name }));
		open('machines', machines[machines.length - 1]);
	}

	function duplicateEnvironment(environment: Environment) {
		const name = m.copy_of({ name: environment.name });

		environments.push({ ...environment, name });
		toast.success(m.duplicated({ name }));
		open('environments', environments[environments.length - 1]);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 800));

		if (!target) return;

		target.remove();
		toast.success(target.done);
	}

	function without<Item>(items: Item[], item: Item) {
		return () => items.splice(items.indexOf(item), 1);
	}
</script>

<svelte:head>
	<title>{m.machines_title()} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<h1 class="text-sm font-medium">{m.machines_title()}</h1>
</header>

<main class="flex flex-col gap-4 p-6">
	<Tabs.Root bind:value={tab}>
		<div class="flex items-center justify-between gap-4">
			<Tabs.List>
				<Tabs.Trigger value="machines">{m.machines_tab_machines()}</Tabs.Trigger>
				<Tabs.Trigger value="models">{m.machines_tab_models()}</Tabs.Trigger>
				<Tabs.Trigger value="environments">{m.machines_tab_environments()}</Tabs.Trigger>
			</Tabs.List>
			<div class="flex items-center gap-2">
				<SearchInput bind:value={views[tab].search} />
				<Button onclick={() => (creating = tab)}>
					<PlusIcon />{addLabels[tab]()}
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
							<Table.Head class="w-16"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.machines.rows as machine (machine)}
							{@const state = states[machine.state]}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('machines', machine)}
							>
								<Table.Cell class="font-medium">{machine.name}</Table.Cell>
								<Table.Cell>{machine.model}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{millimetre.format(Number(machine.nozzle))}
								</Table.Cell>
								<Table.Cell>{machine.environment}</Table.Cell>
								<Table.Cell>
									<DropdownMenu.Root>
										<DropdownMenu.Trigger
											class="rounded-4xl outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
											aria-label={m.machine_state_change()}
										>
											<Badge variant={state.variant} class="cursor-pointer">
												<state.icon />{state.label()}<ChevronDownIcon />
											</Badge>
										</DropdownMenu.Trigger>
										<DropdownMenu.Content align="start" class="w-auto">
											<DropdownMenu.RadioGroup
												value={machine.state}
												onValueChange={(value) => changeState(machine, value as State)}
											>
												{#each Object.entries(states) as [key, option] (key)}
													<DropdownMenu.RadioItem value={key}>
														<option.icon />{option.label()}
													</DropdownMenu.RadioItem>
												{/each}
											</DropdownMenu.RadioGroup>
										</DropdownMenu.Content>
									</DropdownMenu.Root>
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => duplicateMachine(machine)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: machine.name }),
												description: m.machine_delete_description(),
												done: m.machine_deleted(),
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
							<Table.Head class="w-16"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.models.rows as model (model)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('models', model)}
							>
								<Table.Cell class="font-medium">{model.brand}</Table.Cell>
								<Table.Cell class="font-medium">{model.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{m.model_power_value({ watts: number.format(Number(model.power)) })}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{m.model_lifetime_value({ hours: number.format(Number(model.lifetime)) })}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{machinesOf(model).length}</Table.Cell>
								<Table.Cell>
									<RowMenu
										ondelete={() => {
											const used = machinesOf(model);

											askDeletion({
												title: m.delete_title({ name: modelName(model) }),
												description: used.length
													? m.model_delete_cascade_description()
													: m.model_delete_description(),
												alsoDeleted: used.map((machine) => machine.name),
												done: m.model_deleted(),
												remove: without(models, model)
											});
										}}
									/>
								</Table.Cell>
							</Table.Row>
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
							<Table.Head class="w-16"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.environments.rows as environment (environment)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && open('environments', environment)}
							>
								<Table.Cell class="font-medium">{environment.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(Number(environment.electricity))}/kWh
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(Number(environment.utilization) / 100)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(Number(environment.fixedCosts ?? 0) / 12)}{m.per_month()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(Number(environment.labourRate))}{m.per_hour()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machinesIn(environment).length}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => duplicateEnvironment(environment)}
										ondelete={() => {
											const used = machinesIn(environment);

											askDeletion({
												title: m.delete_title({ name: environment.name }),
												description: used.length
													? m.environment_delete_cascade_description()
													: m.environment_delete_description(),
												alsoDeleted: used.map((machine) => machine.name),
												done: m.environment_deleted(),
												remove: without(environments, environment)
											});
										}}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.environments} />
			</div>
		</Tabs.Content>
	</Tabs.Root>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating ? addLabels[creating]() : ''}</Dialog.Title>
			<Dialog.Description>{m.create_essentials()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#if creating === 'machines'}
				<MachineFields bind:machine={drafts.machines as Machine} full={false} onchange={() => {}} />
			{:else if creating === 'models'}
				<ModelFields bind:model={drafts.models as Model} full={false} />
			{:else if creating === 'environments'}
				<EnvironmentFields bind:environment={drafts.environments as Environment} full={false} />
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
