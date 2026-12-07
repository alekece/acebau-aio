<script lang="ts">
	import EyeIcon from '@lucide/svelte/icons/eye';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the pointer rests on an action before its label appears. */
	const TOOLTIP_DELAY = 600;

	let {
		warning,
		href,
		onedit,
		ondelete
	}: {
		/** Something the row lacks, shown before the actions; clicking it starts fixing it. */
		warning?: { label: string; onclick: () => void };
		/** The item's own page, opened before the other actions. */
		href?: string;
		onedit: () => void;
		/** Without it, the row offers no deletion. */
		ondelete?: () => void;
	} = $props();
</script>

<Tooltip.Provider delayDuration={TOOLTIP_DELAY}>
	<div class="flex justify-end gap-1">
		{#if warning}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							aria-label={warning.label}
							onclick={warning.onclick}
						>
							<TriangleAlertIcon />
						</Button>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>{warning.label}</Tooltip.Content>
			</Tooltip.Root>
		{/if}
		{#if href}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<Button {...props} variant="ghost" size="icon-sm" {href} aria-label={m.open()}>
							<EyeIcon />
						</Button>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>{m.open()}</Tooltip.Content>
			</Tooltip.Root>
		{/if}
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<Button {...props} variant="ghost" size="icon-sm" aria-label={m.edit()} onclick={onedit}>
						<PencilIcon />
					</Button>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content>{m.edit()}</Tooltip.Content>
		</Tooltip.Root>
		{#if ondelete}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							class="hover:text-destructive"
							aria-label={m.delete()}
							onclick={ondelete}
						>
							<Trash2Icon />
						</Button>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>{m.delete()}</Tooltip.Content>
			</Tooltip.Root>
		{/if}
	</div>
</Tooltip.Provider>
