import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { exactly } from '#lib/format.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type Machine = components['schemas']['MachineReportRecord'];
export type MachineInput = components['schemas']['Machine'];
export type MachineState = components['schemas']['MachineState'];
export type Model = components['schemas']['ModelRecord'];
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

/**
 * The kinds of data a save of each kind changes, as reads name them: a model or an environment also changes the
 * figures of its machines.
 */
export const changes = {
	machines: ['machines'],
	models: ['models', 'machines'],
	environments: ['environments', 'machines']
} as const satisfies Record<string, readonly string[]>;

/** The API address of a machine, which names its saves and loads across pages. */
export function machineResource(id: number) {
	return `/api/machines/${id}`;
}

/** The fields of a machine the API accepts, without its identifier, state and figures. */
export function machineInput(machine: Machine): MachineInput {
	const {
		nickname,
		model_id,
		environment_id,
		purchase_price,
		additional_parts,
		nozzle_diameter,
		purchase_date,
		printed_time
	} = machine;

	return {
		nickname,
		model_id,
		environment_id,
		purchase_price,
		additional_parts,
		nozzle_diameter,
		purchase_date,
		printed_time
	};
}

/** Saves the machine's new state, and only its state; gives the machine as saved. */
export function saveState(id: number, state: MachineState) {
	return ApiError.unwrap(
		api.PUT('/api/machines/{id}/state', { params: { path: { id } }, body: state })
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
export type MachineDraft = Omit<MachineInput, 'model_id' | 'environment_id'> &
	Partial<Pick<MachineInput, 'model_id' | 'environment_id'>>;
