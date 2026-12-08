<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the pointer rests on an action before its label appears. */
	const TOOLTIP_DELAY = 600;

	let {
		warning,
		onduplicate,
		ondelete
	}: {
		/** Something the item lacks, shown first; following it starts fixing it. */
		warning?: { label: string; onclick: () => void };
		onduplicate?: () => void;
		ondelete: () => void;
	} = $props();
</script>

<!-- The actions show as icons on a wide screen and gather in a menu on a narrow one. -->
<div class="flex justify-end gap-2">
	<Tooltip.Provider delayDuration={TOOLTIP_DELAY}>
		{#if warning}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							class="text-muted-foreground hover:text-foreground"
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
		{#if onduplicate}
			<Tooltip.Root>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							class="hidden text-muted-foreground hover:text-foreground md:inline-flex"
							aria-label={m.duplicate()}
							onclick={onduplicate}
						>
							<CopyIcon />
						</Button>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>{m.duplicate()}</Tooltip.Content>
			</Tooltip.Root>
		{/if}
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="ghost"
						size="icon-sm"
						class="hidden text-muted-foreground hover:text-destructive md:inline-flex"
						aria-label={m.delete()}
						onclick={ondelete}
					>
						<Trash2Icon />
					</Button>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content>{m.delete()}</Tooltip.Content>
		</Tooltip.Root>
	</Tooltip.Provider>

	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="ghost"
					size="icon-sm"
					class="md:hidden"
					aria-label={m.row_actions()}
				>
					<EllipsisIcon />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end" class="w-auto">
			{#if onduplicate}
				<DropdownMenu.Item onclick={onduplicate}><CopyIcon />{m.duplicate()}</DropdownMenu.Item>
				<DropdownMenu.Separator />
			{/if}
			<DropdownMenu.Item variant="destructive" onclick={ondelete}>
				<Trash2Icon />{m.delete()}
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>
