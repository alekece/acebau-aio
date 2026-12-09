import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { exactly } from '#lib/format.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type Machine = components['schemas']['MachineView'];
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

/** How many micrometres, the unit the API counts nozzle diameters in, make a millimetre. */
export const MICROMETRES_PER_MILLIMETRE = 1000;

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

/**
 * What a save of a record changes, as reads name what they show: every record of its kind, such as `machines`, and
 * the record itself, such as `machines/3`. A machine's figures also show its model and its environment.
 */
export function changesOf(kind: 'machines' | 'models' | 'environments', id: number) {
	return [kind, `${kind}/${id}`];
}

/**
 * The kind of data saying which model and environment each machine belongs to: the machine counts of models and
 * environments and their lists of machines show it.
 */
export const PLACEMENTS = 'machine-placements';

type Placement = Pick<Machine, 'machine_model_id' | 'environment_id'>;

/**
 * What a save of the machine `id` changes when it moves it from `saved` to `current`. A move also changes where it
 * is placed and the figures of the machines in the environments it leaves and joins, which share their fixed costs.
 */
export function machineChangesOf(id: number, saved: Placement, current: Placement) {
	const changes = changesOf('machines', id);

	if (saved.environment_id !== current.environment_id) {
		return [
			...changes,
			PLACEMENTS,
			`environments/${saved.environment_id}`,
			`environments/${current.environment_id}`
		];
	}

	if (saved.machine_model_id !== current.machine_model_id) return [...changes, PLACEMENTS];

	return changes;
}

/** What the figures of a machine show besides the machine itself: its model and its environment. */
export function figuresOf(machine: Placement) {
	return [`models/${machine.machine_model_id}`, `environments/${machine.environment_id}`];
}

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
		api.PATCH('/api/machines/{id}', { params: { path: { id } }, body: patch })
	);
}

export function modelName(model: Pick<Model, 'brand' | 'name'>) {
	return `${model.brand} ${model.name}`;
}

/** A nozzle's diameter in millimetres, the unit it is shown and searched in. */
export function nozzleMillimetres(machine: Pick<Machine, 'nozzle_diameter'>) {
	return new Big(machine.nozzle_diameter).div(MICROMETRES_PER_MILLIMETRE);
}

/** A nozzle's diameter as tables show it, such as « 0,4 mm ». */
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
