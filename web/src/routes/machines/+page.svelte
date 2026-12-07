<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowActions from '#lib/components/RowActions.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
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
	import { TableView } from '#lib/table-view.svelte.js';

	type Tab = 'machines' | 'models' | 'environments';

	/** Share of its lifetime from which a machine is flagged as ageing; the API will provide it from its configuration. */
	const LIFETIME_WARNING = 0.8;

	const states = {
		available: { label: m.state_available, icon: CircleCheckIcon, variant: 'success' },
		maintenance: { label: m.state_maintenance, icon: WrenchIcon, variant: 'warning' },
		broken: { label: m.state_broken, icon: TriangleAlertIcon, variant: 'destructive' }
	} as const;

	// Example data to validate the style; the real screen reads it from the API.
	type State = keyof typeof states;

	let machines = $state<
		{
			name: string;
			model: string;
			environment: string;
			state: State;
			cost: number;
			lifetimeUsed: number;
			nozzle: number;
		}[]
	>([
		{
			name: 'Bambi',
			model: 'Bambu Lab P1S',
			environment: 'Atelier maison',
			state: 'available',
			cost: 0.22,
			lifetimeUsed: 0.32,
			nozzle: 0.4
		},
		{
			name: 'Krakken',
			model: 'Creality K2 Plus',
			environment: 'Atelier maison',
			state: 'maintenance',
			cost: 0.31,
			lifetimeUsed: 0.08,
			nozzle: 0.4
		},
		{
			name: 'Vieille',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'broken',
			cost: 0.18,
			lifetimeUsed: 0.86,
			nozzle: 0.6
		},
		{
			name: 'Origine',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'available',
			cost: 0.18,
			lifetimeUsed: 1.24,
			nozzle: 0.4
		}
	]);

	const models = [
		{ brand: 'Bambu Lab', name: 'P1S', power: '110 W', lifetime: 25000 },
		{ brand: 'Creality', name: 'K2 Plus', power: '350 W', lifetime: 25000 },
		{ brand: 'Prusa', name: 'MK3S+', power: '80 W', lifetime: 30000 }
	];

	const environments = [
		{ name: 'Atelier maison', electricity: 0.18, utilization: 0.5, fixedCosts: 0, labourRate: 20 },
		{ name: 'Local Lorient', electricity: 0.21, utilization: 0.35, fixedCosts: 450, labourRate: 20 }
	];

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const hours = new Intl.NumberFormat(getLocale());
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	let tab = $state<Tab>('machines');
	let editor = $state<{ tab: Tab; editing: boolean } | null>(null);
	let deletion = $state<{
		title: string;
		description: string;
		done: string;
		alsoDeleted?: string[];
	} | null>(null);
	let deleting = $state(false);
	let draft = $state({ model: 'Bambu Lab P1S', environment: 'Atelier maison' });

	const views = {
		machines: new TableView(() => machines, {
			name: (machine) => machine.name,
			model: (machine) => machine.model,
			nozzle: (machine) => machine.nozzle,
			environment: (machine) => machine.environment,
			state: (machine) => states[machine.state].label(),
			cost: (machine) => machine.cost,
			lifetime: (machine) => machine.lifetimeUsed
		}),
		models: new TableView(() => models, {
			brand: (model) => model.brand,
			name: (model) => model.name,
			power: (model) => model.power,
			lifetime: (model) => model.lifetime,
			machines: (model) =>
				machinesOf((machine) => machine.model === `${model.brand} ${model.name}`).length
		}),
		environments: new TableView(() => environments, {
			name: (environment) => environment.name,
			electricity: (environment) => environment.electricity,
			utilization: (environment) => environment.utilization,
			fixedCosts: (environment) => environment.fixedCosts,
			labourRate: (environment) => environment.labourRate,
			machines: (environment) =>
				machinesOf((machine) => machine.environment === environment.name).length
		})
	};

	const addLabels: Record<Tab, () => string> = {
		machines: m.machines_add,
		models: m.model_add,
		environments: m.environment_add
	};

	function lifetimeTone(used: number) {
		if (used >= 1) return 'destructive';
		if (used >= LIFETIME_WARNING) return 'warning';

		return 'success';
	}

	async function save(message: string) {
		const target = editor;

		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(message);
		setTimeout(() => {
			if (editor === target) editor = null;
		}, 700);
	}

	function changeState(machine: (typeof machines)[number], state: State) {
		machine.state = state;
		toast.success(m.machine_state_changed({ name: machine.name, state: states[state].label() }));
	}

	function machinesOf(belongs: (machine: (typeof machines)[number]) => boolean) {
		return machines.filter(belongs).map((machine) => machine.name);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 800));
		if (target) toast.success(target.done);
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
				<Button onclick={() => (editor = { tab, editing: false })}>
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
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.machines.rows as machine (machine.name)}
							{@const state = states[machine.state]}
							{@const tone = lifetimeTone(machine.lifetimeUsed)}
							<Table.Row>
								<Table.Cell class="font-medium">{machine.name}</Table.Cell>
								<Table.Cell>{machine.model}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{millimetre.format(machine.nozzle)}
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
								<Table.Cell class="pl-8">
									<div
										class="flex items-center gap-3"
										title={m.machine_lifetime_used({
											percent: percent.format(machine.lifetimeUsed)
										})}
									>
										<Progress value={Math.min(machine.lifetimeUsed, 1) * 100} {tone} />
										<span class="w-11 text-right text-xs tabular-nums">
											{percent.format(machine.lifetimeUsed)}
										</span>
									</div>
								</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => (editor = { tab: 'machines', editing: true })}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: machine.name }),
												description: m.machine_delete_description(),
												done: m.machine_deleted()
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
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.models.rows as model (model.name)}
							<Table.Row>
								<Table.Cell class="font-medium">{model.brand}</Table.Cell>
								<Table.Cell class="font-medium">{model.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{model.power}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{m.model_lifetime_value({ hours: hours.format(model.lifetime) })}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machinesOf((machine) => machine.model === `${model.brand} ${model.name}`).length}
								</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => (editor = { tab: 'models', editing: true })}
										ondelete={() => {
											const used = machinesOf(
												(machine) => machine.model === `${model.brand} ${model.name}`
											);

											askDeletion({
												title: m.delete_title({ name: `${model.brand} ${model.name}` }),
												description: used.length
													? m.model_delete_cascade_description()
													: m.model_delete_description(),
												alsoDeleted: used,
												done: m.model_deleted()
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
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.environments.rows as environment (environment.name)}
							<Table.Row>
								<Table.Cell class="font-medium">{environment.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(environment.electricity)}/kWh
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(environment.utilization)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(environment.fixedCosts)}{m.per_month()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(environment.labourRate)}{m.per_hour()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machinesOf((machine) => machine.environment === environment.name).length}
								</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => (editor = { tab: 'environments', editing: true })}
										ondelete={() => {
											const used = machinesOf(
												(machine) => machine.environment === environment.name
											);

											askDeletion({
												title: m.delete_title({ name: environment.name }),
												description: used.length
													? m.environment_delete_cascade_description()
													: m.environment_delete_description(),
												alsoDeleted: used,
												done: m.environment_deleted()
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

<Dialog.Root open={editor?.tab === 'machines'} onOpenChange={(open) => !open && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.machine_edit() : m.machines_add()}</Dialog.Title>
			<Dialog.Description>{m.machine_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="name" required>{m.machine_name()}</Field.Label>
				<Input id="name" required value="Bambi 2" />
			</Field.Field>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="model" required>{m.machine_model()}</Field.Label>
					<Select.Root type="single" bind:value={draft.model}>
						<Select.Trigger id="model" aria-required="true" class="w-full">
							{draft.model}
						</Select.Trigger>
						<Select.Content>
							{#each models as model (model.name)}
								{@const name = `${model.brand} ${model.name}`}
								<Select.Item value={name} label={name} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
				<Field.Field>
					<Field.Label for="environment" required>{m.machine_environment()}</Field.Label>
					<Select.Root type="single" bind:value={draft.environment}>
						<Select.Trigger id="environment" aria-required="true" class="w-full">
							{draft.environment}
						</Select.Trigger>
						<Select.Content>
							{#each environments as environment (environment.name)}
								<Select.Item value={environment.name} label={environment.name} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="price" required>{m.machine_purchase_price()}</Field.Label>
					<QuantityInput
						id="price"
						required
						value="549"
						units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="parts">{m.machine_setup_parts()}</Field.Label>
					<QuantityInput
						id="parts"
						value="45"
						units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
					/>
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="nozzle" required>{m.machine_nozzle()}</Field.Label>
					<QuantityInput id="nozzle" required value="0.4" units={[{ label: 'mm', factor: 1 }]} />
				</Field.Field>
				<Field.Field>
					<Field.Label for="date">{m.machine_purchase_date()}</Field.Label>
					<Input id="date" type="date" value="2026-11-02" />
				</Field.Field>
			</div>
			<Field.Field>
				<HintedLabel
					for="printed-hours"
					required
					label={m.machine_printed_hours()}
					hint={m.machine_printed_hours_hint()}
				/>
				<QuantityInput
					id="printed-hours"
					required
					value="7008"
					units={[{ label: m.unit_hour(), factor: 1 }]}
				/>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.machine_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={editor?.tab === 'models'} onOpenChange={(open) => !open && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.model_edit() : m.model_add()}</Dialog.Title>
			<Dialog.Description>{m.model_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="brand" required>{m.model_brand()}</Field.Label>
					<Input id="brand" required value="Bambu Lab" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="model-name" required>{m.model_name()}</Field.Label>
					<Input id="model-name" required value="H2D" />
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="power" required>{m.model_power()}</Field.Label>
					<QuantityInput
						id="power"
						required
						value="200"
						units={[
							{ label: 'W', factor: 1 },
							{ label: 'kW', factor: 1000 }
						]}
					/>
				</Field.Field>
				<Field.Field>
					<HintedLabel
						for="lifetime"
						required
						label={m.model_lifetime()}
						hint={m.model_lifetime_hint()}
					/>
					<QuantityInput
						id="lifetime"
						required
						value="21900"
						units={[{ label: m.unit_hour(), factor: 1 }]}
					/>
				</Field.Field>
			</div>
			<Field.Field>
				<Field.Label for="maintenance">{m.model_maintenance()}</Field.Label>
				<QuantityInput
					id="maintenance"
					value="165"
					units={[{ label: m.unit_excluding_vat_year(), factor: 1 }]}
				/>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.model_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.tab === 'environments'}
	onOpenChange={(open) => !open && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.environment_edit() : m.environment_add()}</Dialog.Title>
			<Dialog.Description>{m.environment_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="environment-name" required>{m.environment_name()}</Field.Label>
				<Input id="environment-name" required value="Local Lorient" />
			</Field.Field>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="electricity" required>{m.environment_electricity()}</Field.Label>
					<QuantityInput
						id="electricity"
						required
						value="0.21"
						units={[{ label: m.unit_excluding_vat_kwh(), factor: 1 }]}
					/>
				</Field.Field>
				<Field.Field>
					<HintedLabel
						for="utilization"
						required
						label={m.environment_utilization()}
						hint={m.environment_utilization_hint()}
					/>
					<QuantityInput
						id="utilization"
						required
						value="35"
						units={[{ label: m.unit_percent(), factor: 1 }]}
					/>
				</Field.Field>
			</div>
			<Field.Field>
				<HintedLabel
					for="fixed-costs"
					label={m.environment_fixed_costs()}
					hint={m.environment_fixed_costs_hint()}
				/>
				<QuantityInput
					id="fixed-costs"
					value="5400"
					units={[
						{ label: m.unit_excluding_vat_month(), factor: 12 },
						{ label: m.unit_excluding_vat_year(), factor: 1 }
					]}
				/>
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="labour-rate"
					required
					label={m.environment_labour_rate()}
					hint={m.environment_labour_rate_hint()}
				/>
				<QuantityInput
					id="labour-rate"
					required
					value="20"
					units={[{ label: m.unit_excluding_vat_hour(), factor: 1 }]}
				/>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.environment_saved())}>{m.save()}</ActionButton>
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
