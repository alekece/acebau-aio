import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { euros, exactly } from '#lib/format.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type Machine = components['schemas']['MachineResponse'];
export type NewMachine = components['schemas']['Machine'];
export type MachinePatch = components['schemas']['MachinePatch'];
export type MachineState = components['schemas']['MachineState'];
export type Model = components['schemas']['MachineModelRecord'];
export type Environment = components['schemas']['EnvironmentRecord'];

/** Each state's name and the colour it shows with. */
export const states = {
	available: { label: m.state_available, variant: 'success' },
	maintenance: { label: m.state_maintenance, variant: 'warning' },
	broken: { label: m.state_broken, variant: 'destructive' }
} as const satisfies Record<MachineState, unknown>;

/** The colour of the lifetime used, as the API rates it against the configured warning. */
export const lifetimeTones = {
	sound: 'success',
	ageing: 'warning',
	worn_out: 'destructive'
} as const satisfies Record<Machine['lifetime'], string>;

/** What an hour of printing costs, or a dash when the cost is unavailable. */
export function hourlyCostText(machine: Pick<Machine, 'hourly_cost'>) {
	return machine.hourly_cost === null
		? '—'
		: `${exactly(euros(), machine.hourly_cost)}${m.per_hour()}`;
}

/** A machine's printed or rated time in hours. */
export function machineHoursText(seconds: string | Big) {
	const number = new Intl.NumberFormat(getLocale());
	return m.model_lifetime_value({ hours: exactly(number, new Big(seconds).div(SECONDS_PER_HOUR)) });
}

/** The share of rated lifetime used, including percentages above 100. */
export function lifetimeUsedText(machine: Pick<Machine, 'lifetime_used'>) {
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });

	return machine.lifetime_used === null ? '—' : exactly(percent, machine.lifetime_used);
}

/** How many micrometres, the unit the API counts nozzle diameters in, make a millimetre. */
export const MICROMETRES_PER_MILLIMETRE = 1000;

/** How many seconds, the unit the API counts times in, make a minute. */
export const SECONDS_PER_MINUTE = 60;

/** How many seconds, the unit the API counts times in, make an hour. */
export const SECONDS_PER_HOUR = 3600;

/** The units a time is typed in, minutes and hours. */
export const timeUnits = () => [
	{ name: 'min', label: m.unit_minute(), factor: SECONDS_PER_MINUTE },
	{ name: 'h', label: m.unit_hour(), factor: SECONDS_PER_HOUR }
];

/** The fields of a machine a change may hold: all but its identifier and its figures. */
export const MACHINE_FIELDS = [
	'nickname',
	'machine_model_id',
	'environment_id',
	'purchase_price',
	'additional_parts',
	'nozzle_diameter',
	'purchase_date',
	'printed_time',
	'state'
] as const satisfies ReadonlyArray<keyof MachinePatch>;

/** The API address of a machine, which names its saves and loads across pages. */
export function machineResource(id: number) {
	return `/api/machines/${id}`;
}

/** The fields of a machine to create a copy of it, available, without its identifier and figures. */
export function newMachine(machine: Machine): MachineDraft {
	const {
		nickname,
		machine_model_id,
		environment_id,
		purchase_price,
		additional_parts,
		nozzle_diameter,
		purchase_date,
		printed_time
	} = machine;

	return {
		nickname,
		machine_model_id,
		environment_id,
		purchase_price,
		additional_parts,
		nozzle_diameter,
		purchase_date,
		printed_time,
		state: 'available'
	};
}

/** Saves the fields of `patch` on the machine `id`; gives the machine as saved, with its figures. */
export function patchMachine(id: number, patch: MachinePatch) {
	return ApiError.unwrap(
		api.PATCH('/api/machines/{machine_id}', { params: { path: { machine_id: id } }, body: patch })
	);
}

export function modelName(model: Pick<Model, 'brand' | 'name'>) {
	return `${model.brand} ${model.name}`;
}

/** A nozzle's diameter in millimetres. */
export function nozzleMillimetres(machine: Pick<Machine, 'nozzle_diameter'>) {
	return new Big(machine.nozzle_diameter).div(MICROMETRES_PER_MILLIMETRE);
}

/** A nozzle's diameter for display, such as « 0,4 mm ». */
export function nozzleText(machine: Pick<Machine, 'nozzle_diameter'>) {
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});

	return exactly(millimetre, nozzleMillimetres(machine));
}

/** A machine being created, whose model and environment may not be picked yet. */
export type MachineDraft = Omit<NewMachine, 'machine_model_id' | 'environment_id'> &
	Partial<Pick<NewMachine, 'machine_model_id' | 'environment_id'>>;
