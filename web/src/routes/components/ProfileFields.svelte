<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { modelName, type Model } from '../machines/machines.js';
	import { profileUnits, type ProfileForm } from './pieces.js';

	let {
		profile = $bindable(),
		models
	}: {
		profile: ProfileForm;
		/** The machine models a profile can be for. */
		models: Model[];
	} = $props();

	const model = $derived(models.find((item) => item.id === profile.machine_model_id));
</script>

<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<Field.Label for="profile-model" required>{m.profile_model()}</Field.Label>
		<Select.Root
			type="single"
			bind:value={
				() => String(profile.machine_model_id ?? ''),
				(id) => (profile.machine_model_id = Number(id))
			}
		>
			<Select.Trigger id="profile-model" aria-required="true" class="w-full">
				{model ? modelName(model) : m.recipe_choose()}
			</Select.Trigger>
			<Select.Content>
				{#each models as item (item.id)}
					<Select.Item value={String(item.id)} label={modelName(item)} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
	<Field.Field>
		<Field.Label for="profile-nozzle" required>{m.machine_nozzle()}</Field.Label>
		<QuantityInput
			id="profile-nozzle"
			required
			bind:value={profile.nozzle_diameter}
			units={profileUnits.nozzle()}
		/>
	</Field.Field>
</div>
<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<Field.Label for="profile-time" required>{m.profile_time()}</Field.Label>
		<QuantityInput
			id="profile-time"
			required
			bind:value={profile.printing_time}
			preferred={display.duration_unit}
			units={profileUnits.time()}
		/>
	</Field.Field>
	<Field.Field>
		<Field.Label for="profile-grams" required>{m.piece_filament()}</Field.Label>
		<QuantityInput
			id="profile-grams"
			required
			bind:value={profile.filament_mass}
			preferred={display.mass_unit}
			units={profileUnits.mass()}
		/>
	</Field.Field>
</div>
<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<HintedLabel
			for="profile-plate"
			required
			label={m.profile_per_plate()}
			hint={m.profile_per_plate_hint()}
		/>
		<QuantityInput
			id="profile-plate"
			required
			bind:value={profile.pieces_per_plate}
			units={[{ label: m.unit_piece(), factor: 1 }]}
		/>
	</Field.Field>
	<Field.Field>
		<HintedLabel
			for="profile-quality"
			label={m.profile_quality()}
			hint={m.profile_quality_hint()}
		/>
		<QualityRating id="profile-quality" editable bind:value={profile.quality} />
	</Field.Field>
</div>
