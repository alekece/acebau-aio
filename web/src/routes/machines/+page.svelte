<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DetailSheet from '#lib/components/DetailSheet.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Autosave } from '#lib/autosave.svelte.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	type Tab = 'machines' | 'models' | 'environments';

	/** Share of its lifetime from which a machine is flagged as ageing; the API will provide it from its configuration. */
	const LIFETIME_WARNING = 0.8;

	const states = {
		available: { label: m.state_available, icon: CircleCheckIcon, variant: 'success' },
		maintenance: { label: m.state_maintenance, icon: WrenchIcon, variant: 'warning' },
		broken: { label: m.state_broken, icon: TriangleAlertIcon, variant: 'destructive' }
	} as const;

	type State = keyof typeof states;

	// Example data to validate the style; the real screen reads it from the API, which also calculates the hourly
	// cost and the lifetime used. Quantities are exact decimal strings, as the API sends them.
	type Machine = {
		name: string;
		model: string;
		environment: string;
		state: State;
		price: string;
		parts?: string;
		nozzle: string;
		purchased: string;
		printedHours: string;
		cost: number;
		lifetimeUsed: number;
	};
	type Model = {
		brand: string;
		name: string;
		power: string;
		lifetime: string;
		maintenance?: string;
	};
	type Environment = {
		name: string;
		electricity: string;
		utilization: string;
		fixedCosts?: string;
		labourRate: string;
	};

	let machines = $state<Machine[]>([
		{
			name: 'Bambi',
			model: 'Bambu Lab P1S',
			environment: 'Atelier maison',
			state: 'available',
			price: '549',
			parts: '45',
			nozzle: '0.4',
			purchased: '2025-03-14',
			printedHours: '8000',
			cost: 0.22,
			lifetimeUsed: 0.32
		},
		{
			name: 'Krakken',
			model: 'Creality K2 Plus',
			environment: 'Atelier maison',
			state: 'maintenance',
			price: '1199',
			nozzle: '0.4',
			purchased: '2026-09-02',
			printedHours: '2000',
			cost: 0.31,
			lifetimeUsed: 0.08
		},
		{
			name: 'Vieille',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'broken',
			price: '799',
			nozzle: '0.6',
			purchased: '2021-05-20',
			printedHours: '25800',
			cost: 0.18,
			lifetimeUsed: 0.86
		},
		{
			name: 'Origine',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'available',
			price: '769',
			nozzle: '0.4',
			purchased: '2020-01-10',
			printedHours: '37200',
			cost: 0.18,
			lifetimeUsed: 1.24
		}
	]);

	let models = $state<Model[]>([
		{ brand: 'Bambu Lab', name: 'P1S', power: '110', lifetime: '25000', maintenance: '55' },
		{ brand: 'Creality', name: 'K2 Plus', power: '350', lifetime: '25000', maintenance: '120' },
		{ brand: 'Prusa', name: 'MK3S+', power: '80', lifetime: '30000', maintenance: '80' }
	]);

	let environments = $state<Environment[]>([
		{
			name: 'Atelier maison',
			electricity: '0.18',
			utilization: '50',
			fixedCosts: '0',
			labourRate: '20'
		},
		{
			name: 'Local Lorient',
			electricity: '0.21',
			utilization: '35',
			fixedCosts: '5400',
			labourRate: '20'
		}
	]);

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const number = new Intl.NumberFormat(getLocale());
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	let tab = $state<Tab>('machines');
	let creating = $state<Tab | null>(null);
	let opened = $state<
		| { tab: 'machines'; item: Machine }
		| { tab: 'models'; item: Model }
		| { tab: 'environments'; item: Environment }
		| null
	>(null);
	let deletion = $state<{
		title: string;
		description: string;
		done: string;
		alsoDeleted?: string[];
		remove: () => void;
	} | null>(null);
	let deleting = $state(false);
	let drafts = $state(newDrafts());

	// Each change in a panel is sent as soon as it is made.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const views = {
		machines: new TableView(() => machines, {
			name: (machine) => machine.name,
			model: (machine) => machine.model,
			nozzle: (machine) => Number(machine.nozzle),
			environment: (machine) => machine.environment,
			state: (machine) => states[machine.state].label(),
			cost: (machine) => machine.cost,
			lifetime: (machine) => machine.lifetimeUsed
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

	function modelName(model: Model) {
		return `${model.brand} ${model.name}`;
	}

	function machinesOf(model: Model) {
		return machines.filter((machine) => machine.model === modelName(model));
	}

	function machinesIn(environment: Environment) {
		return machines.filter((machine) => machine.environment === environment.name);
	}

	function lifetimeTone(used: number) {
		if (used >= 1) return 'destructive';
		if (used >= LIFETIME_WARNING) return 'warning';

		return 'success';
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
				opened = { tab: 'machines', item: machines[machines.length - 1] };
			} else if (kind === 'models') {
				models.push({ ...drafts.models, power: drafts.models.power ?? '0' });
				opened = { tab: 'models', item: models[models.length - 1] };
			} else if (kind === 'environments') {
				environments.push({
					...drafts.environments,
					electricity: drafts.environments.electricity ?? '0',
					labourRate: drafts.environments.labourRate ?? '0'
				});
				opened = { tab: 'environments', item: environments[environments.length - 1] };
			}

			creating = null;
			drafts = newDrafts();
		}, 500);
	}

	function duplicateMachine(machine: Machine) {
		machines.push({ ...machine, name: m.copy_of({ name: machine.name }) });
		opened = { tab: 'machines', item: machines[machines.length - 1] };
		toast.success(m.duplicated({ name: opened.item.name }));
	}

	function duplicateEnvironment(environment: Environment) {
		environments.push({ ...environment, name: m.copy_of({ name: environment.name }) });
		opened = { tab: 'environments', item: environments[environments.length - 1] };
		toast.success(m.duplicated({ name: opened.item.name }));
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
							<SortableHead
								view={views.machines}
								column="cost"
								label={m.machine_hourly_cost()}
								class="w-32"
								end
							/>
							<SortableHead
								view={views.machines}
								column="lifetime"
								label={m.machine_lifetime()}
								class="w-56 pl-8"
							/>
							<Table.Head class="w-16"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.machines.rows as machine (machine)}
							{@const state = states[machine.state]}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && (opened = { tab: 'machines', item: machine })}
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
								<Table.Cell class="text-right tabular-nums">
									{euro.format(machine.cost)}{m.per_hour()}
								</Table.Cell>
								<Table.Cell class="pl-8">{@render lifetime(machine)}</Table.Cell>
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
								onclick={(event: MouseEvent) =>
									isRowClick(event) && (opened = { tab: 'models', item: model })}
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
									isRowClick(event) && (opened = { tab: 'environments', item: environment })}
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

{#snippet lifetime(machine: Machine)}
	<div
		class="flex items-center gap-3"
		title={m.machine_lifetime_used({ percent: percent.format(machine.lifetimeUsed) })}
	>
		<Progress
			value={Math.min(machine.lifetimeUsed, 1) * 100}
			tone={lifetimeTone(machine.lifetimeUsed)}
		/>
		<span class="w-11 text-right text-xs tabular-nums">
			{percent.format(machine.lifetimeUsed)}
		</span>
	</div>
{/snippet}

{#snippet choice(id: string, value: string, options: string[], onchange: (value: string) => void)}
	<Select.Root type="single" {value} onValueChange={onchange}>
		<Select.Trigger {id} aria-required="true" class="w-full">{value}</Select.Trigger>
		<Select.Content>
			{#each options as option (option)}
				<Select.Item value={option} label={option} />
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

<!-- The same fields serve creation, with only the essential ones, and the panel, with all of them. -->
{#snippet machineFields(machine: Machine, full: boolean, onchange: () => void)}
	<Field.Field>
		<Field.Label for="machine-name" required>{m.machine_name()}</Field.Label>
		<Input id="machine-name" required bind:value={machine.name} />
	</Field.Field>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.Label for="machine-model" required>{m.machine_model()}</Field.Label>
			{@render choice('machine-model', machine.model, models.map(modelName), (value) => {
				machine.model = value;
				onchange();
			})}
		</Field.Field>
		<Field.Field>
			<Field.Label for="machine-environment" required>{m.machine_environment()}</Field.Label>
			{@render choice(
				'machine-environment',
				machine.environment,
				environments.map((environment) => environment.name),
				(value) => {
					machine.environment = value;
					onchange();
				}
			)}
		</Field.Field>
	</div>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.Label for="machine-price" required>{m.machine_purchase_price()}</Field.Label>
			<QuantityInput
				id="machine-price"
				required
				bind:value={machine.price}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="machine-nozzle" required>{m.machine_nozzle()}</Field.Label>
			<QuantityInput
				id="machine-nozzle"
				required
				bind:value={machine.nozzle}
				units={[{ label: 'mm', factor: 1 }]}
			/>
		</Field.Field>
	</div>
	<Field.Field>
		<HintedLabel
			for="machine-printed-hours"
			required
			label={m.machine_printed_hours()}
			hint={m.machine_printed_hours_hint()}
		/>
		<QuantityInput
			id="machine-printed-hours"
			required
			bind:value={machine.printedHours}
			units={[{ label: m.unit_hour(), factor: 1 }]}
		/>
	</Field.Field>
	{#if full}
		<div class="grid grid-cols-2 gap-4">
			<Field.Field>
				<Field.Label for="machine-parts">{m.machine_setup_parts()}</Field.Label>
				<QuantityInput
					id="machine-parts"
					bind:value={machine.parts}
					units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="machine-date">{m.machine_purchase_date()}</Field.Label>
				<Input id="machine-date" type="date" bind:value={machine.purchased} />
			</Field.Field>
		</div>
	{/if}
{/snippet}

{#snippet modelFields(model: Model, full: boolean)}
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.Label for="model-brand" required>{m.model_brand()}</Field.Label>
			<Input id="model-brand" required bind:value={model.brand} />
		</Field.Field>
		<Field.Field>
			<Field.Label for="model-name" required>{m.model_name()}</Field.Label>
			<Input id="model-name" required bind:value={model.name} />
		</Field.Field>
	</div>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.Label for="model-power" required>{m.model_power()}</Field.Label>
			<QuantityInput
				id="model-power"
				required
				bind:value={model.power}
				units={[
					{ label: 'W', factor: 1 },
					{ label: 'kW', factor: 1000 }
				]}
			/>
		</Field.Field>
		<Field.Field>
			<HintedLabel
				for="model-lifetime"
				required
				label={m.model_lifetime()}
				hint={m.model_lifetime_hint()}
			/>
			<QuantityInput
				id="model-lifetime"
				required
				bind:value={model.lifetime}
				units={[{ label: m.unit_hour(), factor: 1 }]}
			/>
		</Field.Field>
	</div>
	{#if full}
		<Field.Field>
			<Field.Label for="model-maintenance">{m.model_maintenance()}</Field.Label>
			<QuantityInput
				id="model-maintenance"
				bind:value={model.maintenance}
				units={[{ label: m.unit_excluding_vat_year(), factor: 1 }]}
			/>
		</Field.Field>
	{/if}
{/snippet}

{#snippet environmentFields(environment: Environment, full: boolean)}
	<Field.Field>
		<Field.Label for="environment-name" required>{m.environment_name()}</Field.Label>
		<Input id="environment-name" required bind:value={environment.name} />
	</Field.Field>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.Label for="environment-electricity" required>
				{m.environment_electricity()}
			</Field.Label>
			<QuantityInput
				id="environment-electricity"
				required
				bind:value={environment.electricity}
				units={[{ label: m.unit_excluding_vat_kwh(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<HintedLabel
				for="environment-utilization"
				required
				label={m.environment_utilization()}
				hint={m.environment_utilization_hint()}
			/>
			<QuantityInput
				id="environment-utilization"
				required
				bind:value={environment.utilization}
				units={[{ label: m.unit_percent(), factor: 1 }]}
			/>
		</Field.Field>
	</div>
	<Field.Field>
		<HintedLabel
			for="environment-labour-rate"
			required
			label={m.environment_labour_rate()}
			hint={m.environment_labour_rate_hint()}
		/>
		<QuantityInput
			id="environment-labour-rate"
			required
			bind:value={environment.labourRate}
			units={[{ label: m.unit_excluding_vat_hour(), factor: 1 }]}
		/>
	</Field.Field>
	{#if full}
		<Field.Field>
			<HintedLabel
				for="environment-fixed-costs"
				label={m.environment_fixed_costs()}
				hint={m.environment_fixed_costs_hint()}
			/>
			<QuantityInput
				id="environment-fixed-costs"
				bind:value={environment.fixedCosts}
				units={[
					{ label: m.unit_excluding_vat_month(), factor: 12 },
					{ label: m.unit_excluding_vat_year(), factor: 1 }
				]}
			/>
		</Field.Field>
	{/if}
{/snippet}

<DetailSheet
	open={opened !== null}
	title={opened?.tab === 'models' ? modelName(opened.item) : (opened?.item.name ?? '')}
	{autosave}
	onclose={() => (opened = null)}
>
	<!-- A field saves when it is left or, for a choice, when it is picked. -->
	<form
		class="flex flex-col gap-6"
		onchange={() => void autosave.save()}
		onsubmit={(event) => event.preventDefault()}
	>
		{#if opened?.tab === 'machines'}
			{@const machine = opened.item}
			{@const state = states[machine.state]}
			<section class="grid grid-cols-3 gap-3">
				<div class="flex flex-col gap-1.5 rounded-lg border p-3">
					<span class="text-xs text-muted-foreground">{m.machine_state()}</span>
					<span><Badge variant={state.variant}><state.icon />{state.label()}</Badge></span>
				</div>
				<div class="flex flex-col gap-1.5 rounded-lg border p-3">
					<span class="text-xs text-muted-foreground">{m.machine_hourly_cost()}</span>
					<span class="font-medium tabular-nums">{euro.format(machine.cost)}{m.per_hour()}</span>
				</div>
				<div class="flex flex-col gap-1.5 rounded-lg border p-3">
					<span class="text-xs text-muted-foreground">{m.machine_lifetime()}</span>
					{@render lifetime(machine)}
				</div>
			</section>
			<Field.Group>
				{@render machineFields(machine, true, () => void autosave.save())}
			</Field.Group>
		{:else if opened?.tab === 'models'}
			<Field.Group>{@render modelFields(opened.item, true)}</Field.Group>
			<section class="flex flex-col gap-2">
				<h2 class="text-sm font-medium">{m.environment_machines()}</h2>
				<p class="text-sm text-muted-foreground">
					{machinesOf(opened.item)
						.map((machine) => machine.name)
						.join(', ') || '—'}
				</p>
			</section>
		{:else if opened?.tab === 'environments'}
			<Field.Group>{@render environmentFields(opened.item, true)}</Field.Group>
			<section class="flex flex-col gap-2">
				<h2 class="text-sm font-medium">{m.environment_machines()}</h2>
				<p class="text-sm text-muted-foreground">
					{machinesIn(opened.item)
						.map((machine) => machine.name)
						.join(', ') || '—'}
				</p>
			</section>
		{/if}
	</form>
</DetailSheet>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating ? addLabels[creating]() : ''}</Dialog.Title>
			<Dialog.Description>{m.create_essentials()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#if creating === 'machines'}
				{@render machineFields(drafts.machines as Machine, false, () => {})}
			{:else if creating === 'models'}
				{@render modelFields(drafts.models as Model, false)}
			{:else if creating === 'environments'}
				{@render environmentFields(drafts.environments as Environment, false)}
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
