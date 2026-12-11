<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { models, type Profile } from './example.svelte.js';

	let { profile = $bindable() }: { profile: Profile } = $props();
</script>

<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<Field.Label for="profile-model" required>{m.profile_model()}</Field.Label>
		<Select.Root type="single" bind:value={profile.model}>
			<Select.Trigger id="profile-model" aria-required="true" class="w-full">
				{profile.model}
			</Select.Trigger>
			<Select.Content>
				{#each models as model (model)}
					<Select.Item value={model} label={model} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
	<Field.Field>
		<Field.Label for="profile-nozzle" required>{m.machine_nozzle()}</Field.Label>
		<QuantityInput
			id="profile-nozzle"
			required
			bind:value={profile.nozzle}
			units={[{ label: 'mm', factor: 1 }]}
		/>
	</Field.Field>
</div>
<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<Field.Label for="profile-time" required>{m.profile_time()}</Field.Label>
		<QuantityInput
			id="profile-time"
			required
			bind:value={profile.minutes}
			preferred={display.duration_unit}
			units={[
				{ name: 'min', label: m.unit_minute(), factor: 1 },
				{ name: 'h', label: m.unit_hour(), factor: 60 }
			]}
		/>
	</Field.Field>
	<Field.Field>
		<Field.Label for="profile-grams" required>{m.piece_filament()}</Field.Label>
		<QuantityInput
			id="profile-grams"
			required
			bind:value={profile.grams}
			preferred={display.mass_unit}
			units={[
				{ name: 'g', label: 'g', factor: 1 },
				{ name: 'kg', label: 'kg', factor: 1000 }
			]}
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
			bind:value={profile.perPlate}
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
