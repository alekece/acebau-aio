<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import CircleOffIcon from '@lucide/svelte/icons/circle-off';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	type Machine = (typeof machines)[number];

	// Example data to validate the style; the real screen reads machines from the API.
	const machines = [
		{
			name: 'Bambi',
			model: 'Bambu Lab P1S',
			environment: 'Atelier maison',
			state: 'available',
			cost: 0.22,
			lifetimeUsed: 0.32
		},
		{
			name: 'Krakken',
			model: 'Creality K2 Plus',
			environment: 'Atelier maison',
			state: 'maintenance',
			cost: 0.31,
			lifetimeUsed: 0.08
		},
		{
			name: 'Vieille',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'broken',
			cost: 0.18,
			lifetimeUsed: 0.86
		},
		{
			name: 'Origine',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'retired',
			cost: 0.18,
			lifetimeUsed: 1.24
		}
	] as const;

	const states = {
		available: {
			label: m.state_available,
			icon: CircleCheckIcon,
			class: 'border-emerald-600/20 bg-emerald-600/10 text-emerald-700 dark:text-emerald-400'
		},
		maintenance: {
			label: m.state_maintenance,
			icon: WrenchIcon,
			class: 'border-amber-600/20 bg-amber-500/10 text-amber-700 dark:text-amber-400'
		},
		broken: {
			label: m.state_broken,
			icon: TriangleAlertIcon,
			class: 'border-destructive/20 bg-destructive/10 text-destructive'
		},
		retired: {
			label: m.state_retired,
			icon: CircleOffIcon,
			class: 'border-border bg-muted text-muted-foreground'
		}
	} as const;

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });

	// Example models to validate the style.
	const models = [
		{ brand: 'Bambu Lab', name: 'P1S', power: '110 W', lifetime: '5 ans' },
		{ brand: 'Creality', name: 'K2 Plus', power: '350 W', lifetime: '5 ans' },
		{ brand: 'Prusa', name: 'MK3S+', power: '80 W', lifetime: '6 ans' }
	];

	let tab = $state('machines');
	let modelEditorOpen = $state(false);
	let editing = $state<Machine | null>(null);
	let editorOpen = $state(false);
	let deleting = $state<Machine | null>(null);

	function openEditor(machine: Machine | null) {
		editing = machine;
		editorOpen = true;
	}

	async function save() {
		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(m.machine_saved());
		setTimeout(() => (editorOpen = false), 700);
	}

	async function saveModel() {
		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(m.model_saved());
		setTimeout(() => (modelEditorOpen = false), 700);
	}

	function remove() {
		toast.success(m.machine_deleted());
		deleting = null;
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
			{#if tab === 'models'}
				<Button onclick={() => (modelEditorOpen = true)}><PlusIcon />{m.model_add()}</Button>
			{:else}
				<Button onclick={() => openEditor(null)}><PlusIcon />{m.machines_add()}</Button>
			{/if}
		</div>

		<Tabs.Content value="machines" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.machine_name()}</Table.Head>
							<Table.Head>{m.machine_model()}</Table.Head>
							<Table.Head>{m.machine_environment()}</Table.Head>
							<Table.Head>{m.machine_state()}</Table.Head>
							<Table.Head class="text-right">{m.machine_hourly_cost()}</Table.Head>
							<Table.Head class="w-44">{m.machine_lifetime()}</Table.Head>
							<Table.Head class="w-20"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each machines as machine (machine.name)}
							{@const state = states[machine.state]}
							{@const worn = machine.lifetimeUsed > 1}
							<Table.Row class={machine.state === 'retired' ? 'text-muted-foreground' : ''}>
								<Table.Cell class="font-medium">{machine.name}</Table.Cell>
								<Table.Cell>{machine.model}</Table.Cell>
								<Table.Cell>{machine.environment}</Table.Cell>
								<Table.Cell>
									<Badge variant="outline" class={state.class}>
										<state.icon class="size-3.5" />{state.label()}
									</Badge>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(machine.cost)}/h
								</Table.Cell>
								<Table.Cell>
									<div
										class="flex items-center gap-2"
										title={m.machine_lifetime_used({
											percent: percent.format(machine.lifetimeUsed)
										})}
									>
										<Progress
											value={Math.min(machine.lifetimeUsed, 1) * 100}
											class={worn ? 'h-1.5 [&>*]:bg-destructive' : 'h-1.5'}
										/>
										<span
											class="w-12 text-right text-xs tabular-nums {worn ? 'text-destructive' : ''}"
										>
											{percent.format(machine.lifetimeUsed)}
										</span>
									</div>
								</Table.Cell>
								<Table.Cell>
									<div class="flex justify-end gap-1">
										<Tooltip.Root>
											<Tooltip.Trigger>
												{#snippet child({ props })}
													<Button
														{...props}
														variant="ghost"
														size="icon-sm"
														aria-label={m.edit()}
														onclick={() => openEditor(machine)}
													>
														<PencilIcon />
													</Button>
												{/snippet}
											</Tooltip.Trigger>
											<Tooltip.Content>{m.edit()}</Tooltip.Content>
										</Tooltip.Root>
										<Tooltip.Root>
											<Tooltip.Trigger>
												{#snippet child({ props })}
													<Button
														{...props}
														variant="ghost"
														size="icon-sm"
														class="hover:text-destructive"
														aria-label={m.delete()}
														onclick={() => (deleting = machine)}
													>
														<Trash2Icon />
													</Button>
												{/snippet}
											</Tooltip.Trigger>
											<Tooltip.Content>{m.delete()}</Tooltip.Content>
										</Tooltip.Root>
									</div>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
			<p class="mt-2 text-xs text-muted-foreground">{m.example_data()}</p>
		</Tabs.Content>

		<Tabs.Content value="models" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.model_brand()}</Table.Head>
							<Table.Head>{m.model_name()}</Table.Head>
							<Table.Head class="text-right">{m.model_power()}</Table.Head>
							<Table.Head class="text-right">{m.model_lifetime()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each models as model (model.name)}
							<Table.Row>
								<Table.Cell>{model.brand}</Table.Cell>
								<Table.Cell class="font-medium">{model.name}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{model.power}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{model.lifetime}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Tabs.Content>
	</Tabs.Root>
</main>

<Dialog.Root bind:open={editorOpen}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editing ? m.machine_edit() : m.machines_add()}</Dialog.Title>
			<Dialog.Description>{m.machine_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="name">{m.machine_name()}</Field.Label>
				<Input id="name" value={editing?.name ?? ''} />
			</Field.Field>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="price">{m.machine_purchase_price()}</Field.Label>
					<QuantityInput id="price" value="549,00" units={['€ HT']} />
				</Field.Field>
				<Field.Field>
					<Field.Label for="parts">{m.machine_setup_parts()}</Field.Label>
					<QuantityInput id="parts" value="45,00" units={['€ HT']} />
				</Field.Field>
			</div>
			<Field.Field>
				<Field.Label for="date">{m.machine_purchase_date()}</Field.Label>
				<Input id="date" type="date" value="2026-11-02" />
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={save}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<AlertDialog.Root open={deleting !== null} onOpenChange={(open) => !open && (deleting = null)}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>
				{m.machine_delete_title({ name: deleting?.name ?? '' })}
			</AlertDialog.Title>
			<AlertDialog.Description>{m.machine_delete_description()}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{m.cancel()}</AlertDialog.Cancel>
			<AlertDialog.Action
				class="bg-destructive text-white hover:bg-destructive/90"
				onclick={remove}
			>
				{m.delete()}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<Dialog.Root bind:open={modelEditorOpen}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.model_add()}</Dialog.Title>
			<Dialog.Description>{m.model_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="brand">{m.model_brand()}</Field.Label>
					<Input id="brand" value="Bambu Lab" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="model-name">{m.model_name()}</Field.Label>
					<Input id="model-name" value="H2D" />
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="power">{m.model_power()}</Field.Label>
					<QuantityInput id="power" value="200" units={['W', 'kW']} />
				</Field.Field>
				<Field.Field>
					<Field.Label for="lifetime">{m.model_lifetime()}</Field.Label>
					<QuantityInput id="lifetime" value="5" units={[m.unit_year(), m.unit_hour()]} />
				</Field.Field>
			</div>
			<Field.Field>
				<Field.Label for="maintenance">{m.model_maintenance()}</Field.Label>
				<QuantityInput id="maintenance" value="165,00" units={['€ HT/an']} />
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={saveModel}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
