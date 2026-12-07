<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import CircleOffIcon from '@lucide/svelte/icons/circle-off';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import WrenchIcon from '@lucide/svelte/icons/wrench';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Separator } from '#lib/components/ui/separator/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	// Example data to validate the style; the real screen reads machines from the API.
	const machines = [
		{
			name: 'Bambi',
			model: 'Bambu Lab P1S',
			environment: 'Atelier maison',
			state: 'available',
			cost: 0.22,
			years: 3.4
		},
		{
			name: 'Krakken',
			model: 'Creality K2 Plus',
			environment: 'Atelier maison',
			state: 'maintenance',
			cost: 0.31,
			years: 4.6
		},
		{
			name: 'Vieille',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'broken',
			cost: 0.18,
			years: 0.8
		},
		{
			name: 'Origine',
			model: 'Prusa MK3S+',
			environment: 'Atelier maison',
			state: 'retired',
			cost: 0.18,
			years: 0
		}
	] as const;

	const states = {
		available: { label: m.state_available, icon: CircleCheckIcon, variant: 'secondary' },
		maintenance: { label: m.state_maintenance, icon: WrenchIcon, variant: 'outline' },
		broken: { label: m.state_broken, icon: TriangleAlertIcon, variant: 'destructive' },
		retired: { label: m.state_retired, icon: CircleOffIcon, variant: 'outline' }
	} as const;

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const decimal = new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 1 });

	let dialogOpen = $state(false);

	async function save() {
		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(m.machine_saved());
		setTimeout(() => (dialogOpen = false), 900);
	}
</script>

<svelte:head>
	<title>{m.machines_title()} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Separator orientation="vertical" class="mr-1 data-[orientation=vertical]:h-4" />
	<h1 class="text-sm font-medium">{m.machines_title()}</h1>
</header>

<main class="flex flex-col gap-4 p-6">
	<Tabs.Root value="machines">
		<div class="flex items-center justify-between gap-4">
			<Tabs.List>
				<Tabs.Trigger value="machines">{m.machines_tab_machines()}</Tabs.Trigger>
				<Tabs.Trigger value="models">{m.machines_tab_models()}</Tabs.Trigger>
				<Tabs.Trigger value="environments">{m.machines_tab_environments()}</Tabs.Trigger>
			</Tabs.List>

			<Dialog.Root bind:open={dialogOpen}>
				<Dialog.Trigger>
					{#snippet child({ props })}
						<Button {...props}><PlusIcon />{m.machines_add()}</Button>
					{/snippet}
				</Dialog.Trigger>
				<Dialog.Content class="sm:max-w-md">
					<Dialog.Header>
						<Dialog.Title>{m.machines_add()}</Dialog.Title>
						<Dialog.Description>{m.machine_add_description()}</Dialog.Description>
					</Dialog.Header>
					<Field.Group>
						<Field.Field>
							<Field.Label for="name">{m.machine_name()}</Field.Label>
							<Input id="name" value="Bambi 2" />
						</Field.Field>
						<div class="grid grid-cols-2 gap-4">
							<Field.Field>
								<Field.Label for="price">{m.machine_purchase_price()}</Field.Label>
								<Input id="price" inputmode="decimal" value="549,00" />
							</Field.Field>
							<Field.Field>
								<Field.Label for="date">{m.machine_purchase_date()}</Field.Label>
								<Input id="date" type="date" value="2026-11-02" />
							</Field.Field>
						</div>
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
							<Table.Head class="text-right">{m.machine_remaining_life()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each machines as machine (machine.name)}
							{@const state = states[machine.state]}
							<Table.Row class={machine.state === 'retired' ? 'text-muted-foreground' : ''}>
								<Table.Cell class="font-medium">{machine.name}</Table.Cell>
								<Table.Cell>{machine.model}</Table.Cell>
								<Table.Cell>{machine.environment}</Table.Cell>
								<Table.Cell>
									<Badge variant={state.variant}><state.icon />{state.label()}</Badge>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(machine.cost)}/h
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{machine.years > 0 ? m.years_left({ years: decimal.format(machine.years) }) : '—'}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
			<p class="mt-2 text-xs text-muted-foreground">{m.example_data()}</p>
		</Tabs.Content>
	</Tabs.Root>
</main>
