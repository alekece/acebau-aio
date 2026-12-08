import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
import WrenchIcon from '@lucide/svelte/icons/wrench';

import { m } from '#lib/paraglide/messages.js';

export const states = {
	available: { label: m.state_available, icon: CircleCheckIcon, variant: 'success' },
	maintenance: { label: m.state_maintenance, icon: WrenchIcon, variant: 'warning' },
	broken: { label: m.state_broken, icon: TriangleAlertIcon, variant: 'destructive' }
} as const;

export type State = keyof typeof states;

// Example data to validate the style; the real screen reads it from the API, which also calculates the hourly
// cost and the lifetime used. Quantities are exact decimal strings, as the API sends them.
export type Machine = {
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
export type Model = {
	brand: string;
	name: string;
	power: string;
	lifetime: string;
	maintenance?: string;
};
export type Environment = {
	name: string;
	electricity: string;
	utilization: string;
	fixedCosts?: string;
	labourRate: string;
};

export const machines = $state<Machine[]>([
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

export const models = $state<Model[]>([
	{ brand: 'Bambu Lab', name: 'P1S', power: '110', lifetime: '25000', maintenance: '55' },
	{ brand: 'Creality', name: 'K2 Plus', power: '350', lifetime: '25000', maintenance: '120' },
	{ brand: 'Prusa', name: 'MK3S+', power: '80', lifetime: '30000', maintenance: '80' }
]);

export const environments = $state<Environment[]>([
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

/** Share of its lifetime from which a machine is flagged as ageing; the API will provide it from its configuration. */
export const LIFETIME_WARNING = 0.8;

export function modelName(model: Model) {
	return `${model.brand} ${model.name}`;
}

export function machinesOf(model: Model) {
	return machines.filter((machine) => machine.model === modelName(model));
}

export function machinesIn(environment: Environment) {
	return machines.filter((machine) => machine.environment === environment.name);
}

export function lifetimeTone(used: number) {
	if (used >= 1) return 'destructive';
	if (used >= LIFETIME_WARNING) return 'warning';

	return 'success';
}
