<script lang="ts">
	import InfoIcon from '@lucide/svelte/icons/info';

	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the pointer rests on the icon before the hint appears. */
	const HINT_DELAY = 300;

	let {
		hint,
		icon: Icon = InfoIcon,
		warning = false
	}: { hint: string; icon?: typeof InfoIcon; warning?: boolean } = $props();
</script>

<Tooltip.Provider delayDuration={HINT_DELAY}>
	<!-- A dialog focuses its first field on opening; that focus alone must not pop the hint open. -->
	<Tooltip.Root ignoreNonKeyboardFocus>
		<Tooltip.Trigger
			type="button"
			class="rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
			aria-label={m.more_info()}
		>
			<Icon class={warning ? 'size-3.5 text-warning' : 'size-3.5'} />
		</Tooltip.Trigger>
		<Tooltip.Content class="max-w-64">{hint}</Tooltip.Content>
	</Tooltip.Root>
</Tooltip.Provider>
