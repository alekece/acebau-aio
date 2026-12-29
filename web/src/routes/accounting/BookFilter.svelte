<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	let {
		label,
		value,
		choices,
		display = (choice: string) => choice,
		onchange
	}: {
		label: string;
		value?: string;
		choices: string[];
		display?: (choice: string) => string;
		onchange: (value: string | undefined) => void;
	} = $props();
</script>

<div class="grid gap-1.5">
	<span class="text-xs font-medium">{label}</span>
	<Select.Root
		type="single"
		value={value ?? ''}
		onValueChange={(v: string) => onchange(v || undefined)}
	>
		<Select.Trigger class="w-full min-w-0" aria-label={label}>
			<span class="truncate">{value ? display(value) : m.list_all()}</span>
		</Select.Trigger>
		<Select.Content preventScroll>
			<Select.Item value="" label={m.list_all()} />
			{#each choices as choice (choice)}<Select.Item
					value={choice}
					label={display(choice)}
				/>{/each}
		</Select.Content>
	</Select.Root>
</div>
