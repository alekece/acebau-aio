<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Autosave } from '#lib/autosave.svelte.js';
	import EditableTitle from '#lib/components/EditableTitle.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';

	import EnvironmentFields from '../../EnvironmentFields.svelte';
	import {
		environments,
		lifetimeTone,
		machines,
		machinesIn,
		machinesOf,
		modelName,
		models,
		type Machine
	} from '../../example.svelte.js';
	import MachineFields from '../../MachineFields.svelte';
	import ModelFields from '../../ModelFields.svelte';
	import StateBadge from '../../StateBadge.svelte';

	type Kind = 'machines' | 'models' | 'environments';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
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

	// Each change is sent as soon as it is made; the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const kind = $derived(page.params.kind as Kind);
	const index = $derived(Number(page.params.index));
	const machine = $derived(kind === 'machines' ? machines[index] : undefined);
	const model = $derived(kind === 'models' ? models[index] : undefined);
	const environment = $derived(kind === 'environments' ? environments[index] : undefined);
	const title = $derived(
		machine?.name ?? (model ? modelName(model) : undefined) ?? environment?.name ?? ''
	);
	const attached = $derived(model ? machinesOf(model) : environment ? machinesIn(environment) : []);

	function save() {
		void autosave.save();
	}

	function openMachine(item: Machine) {
		void goto(
			resolve('/machines/[kind]/[index]', {
				kind: 'machines',
				index: String(machines.indexOf(item))
			})
		);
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
</header>

<main class="mx-auto flex w-full max-w-3xl flex-col gap-8 p-6">
	<div class="flex flex-col gap-1">
		<div class="flex items-center gap-2">
			<!-- The name is edited in the title itself, as in Linear and Notion. -->
			<h1 class="flex min-w-0 flex-1 flex-col">
				{#if kind === 'machines'}
					<EditableTitle bind:value={machines[index].name} label={m.machine_name()} onsave={save} />
				{:else if kind === 'models'}
					<EditableTitle
						bind:value={models[index].brand}
						label={m.model_brand()}
						class="text-sm font-normal text-muted-foreground md:text-sm"
						onsave={save}
					/>
					<EditableTitle bind:value={models[index].name} label={m.model_name()} onsave={save} />
				{:else}
					<EditableTitle
						bind:value={environments[index].name}
						label={m.environment_name()}
						onsave={save}
					/>
				{/if}
			</h1>
			<SaveStatus {autosave} />
		</div>
		{#if autosave.status === 'failed'}
			<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
		{/if}
	</div>

	{#if machine}
		<section class="grid gap-3 sm:grid-cols-3">
			<div class="flex flex-col gap-1.5 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.machine_state()}</span>
				<span><StateBadge bind:machine={machines[index]} /></span>
			</div>
			<div class="flex flex-col gap-1.5 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.machine_hourly_cost()}</span>
				<span class="font-medium tabular-nums">{euro.format(machine.cost)}{m.per_hour()}</span>
			</div>
			<div class="flex flex-col gap-1.5 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.machine_lifetime()}</span>
				<div class="flex items-center gap-3">
					<Progress
						value={Math.min(machine.lifetimeUsed, 1) * 100}
						tone={lifetimeTone(machine.lifetimeUsed)}
					/>
					<span class="text-xs tabular-nums">{percent.format(machine.lifetimeUsed)}</span>
				</div>
			</div>
		</section>
	{/if}

	<!-- A field saves when it is left or, for a choice, when it is picked. -->
	<form onchange={save} onsubmit={(event) => event.preventDefault()}>
		<Field.Group>
			{#if kind === 'machines' && machine}
				<MachineFields bind:machine={machines[index]} full named={false} onchange={save} />
			{:else if kind === 'models' && model}
				<ModelFields bind:model={models[index]} full named={false} />
			{:else if kind === 'environments' && environment}
				<EnvironmentFields bind:environment={environments[index]} full named={false} />
			{/if}
		</Field.Group>
	</form>

	{#if model || environment}
		<section class="flex flex-col gap-3">
			<h2 class="text-sm font-medium">{m.environment_machines()}</h2>
			{#if attached.length}
				<div class="rounded-lg border">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head class="w-1/3">{m.machine_name()}</Table.Head>
								<Table.Head class="w-1/3">
									{model ? m.machine_environment() : m.machine_model()}
								</Table.Head>
								<Table.Head class="w-24">{m.machine_nozzle()}</Table.Head>
								<Table.Head class="w-44">{m.machine_state()}</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each attached as item (item)}
								<Table.Row
									class="cursor-pointer"
									onclick={(event: MouseEvent) => isRowClick(event) && openMachine(item)}
								>
									<Table.Cell class="font-medium">{item.name}</Table.Cell>
									<Table.Cell>{model ? item.environment : item.model}</Table.Cell>
									<Table.Cell class="tabular-nums">
										{millimetre.format(Number(item.nozzle))}
									</Table.Cell>
									<Table.Cell>
										<StateBadge bind:machine={machines[machines.indexOf(item)]} />
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			{:else}
				<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
					{m.attached_none()}
				</p>
			{/if}
		</section>
	{/if}

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>
