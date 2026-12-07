<script lang="ts">
	import InfoIcon from '@lucide/svelte/icons/info';

	import * as Field from '#lib/components/ui/field/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the pointer rests on the icon before the hint appears. */
	const HINT_DELAY = 300;

	let { for: target, label, hint }: { for: string; label: string; hint: string } = $props();
</script>

<div class="flex items-center gap-1.5">
	<Field.Label for={target}>{label}</Field.Label>
	<Tooltip.Provider delayDuration={HINT_DELAY}>
		<Tooltip.Root>
			<Tooltip.Trigger
				type="button"
				class="rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
				aria-label={m.more_info()}
			>
				<InfoIcon class="size-3.5" />
			</Tooltip.Trigger>
			<Tooltip.Content class="max-w-64">{hint}</Tooltip.Content>
		</Tooltip.Root>
	</Tooltip.Provider>
</div>
