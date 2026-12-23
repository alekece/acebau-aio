<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import LockIcon from '@lucide/svelte/icons/lock';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';

	import IconButton from '#lib/components/IconButton.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		warning,
		download,
		onduplicate,
		deleteBlocked,
		ondelete
	}: {
		/** Something the item lacks, shown first; following it starts fixing it. */
		warning?: { label: string; onclick: () => void };
		download?: string;
		onduplicate?: () => void;
		/** Why the item is kept, shown in place of its delete action. */
		deleteBlocked?: string;
		ondelete: () => void;
	} = $props();
</script>

<!-- The actions show as icons on a wide screen and gather in a menu on a narrow one. -->
<div class="flex justify-end gap-1">
	{#if warning}
		<IconButton label={warning.label} onclick={warning.onclick}><TriangleAlertIcon /></IconButton>
	{/if}
	{#if download}
		<IconButton label={m.download()} href={download} download="" class="hidden lg:inline-flex">
			<DownloadIcon />
		</IconButton>
	{/if}
	{#if onduplicate}
		<IconButton label={m.duplicate()} class="hidden lg:inline-flex" onclick={onduplicate}>
			<CopyIcon />
		</IconButton>
	{/if}
	{#if deleteBlocked}
		<Tooltip.Provider delayDuration={600}>
			<Tooltip.Root disableCloseOnTriggerClick ignoreNonKeyboardFocus>
				<Tooltip.Trigger>
					{#snippet child({ props })}
						<span
							{...props}
							role="img"
							aria-label={deleteBlocked}
							data-row-click-ignore
							class="inline-flex size-8 shrink-0 cursor-default items-center justify-center rounded-md text-muted-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
						>
							<LockIcon class="size-4" aria-hidden="true" />
						</span>
					{/snippet}
				</Tooltip.Trigger>
				<Tooltip.Content>{deleteBlocked}</Tooltip.Content>
			</Tooltip.Root>
		</Tooltip.Provider>
	{:else}
		<IconButton
			label={m.delete()}
			tone="destructive"
			class="hidden lg:inline-flex"
			onclick={ondelete}
		>
			<Trash2Icon />
		</IconButton>
	{/if}

	{#if download || onduplicate || !deleteBlocked}
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="ghost"
						size="icon-sm"
						class="lg:hidden"
						title={m.row_actions()}
						aria-label={m.row_actions()}
					>
						<EllipsisIcon />
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content align="end" class="w-auto">
				{#if download}
					<DropdownMenu.Item>
						{#snippet child({ props })}
							<Button {...props} href={download} download="" variant="ghost" size="sm">
								<DownloadIcon />{m.download()}
							</Button>
						{/snippet}
					</DropdownMenu.Item>
					{#if onduplicate || !deleteBlocked}<DropdownMenu.Separator />{/if}
				{/if}
				{#if onduplicate}
					<DropdownMenu.Item onclick={onduplicate}><CopyIcon />{m.duplicate()}</DropdownMenu.Item>
					{#if !deleteBlocked}<DropdownMenu.Separator />{/if}
				{/if}
				{#if !deleteBlocked}
					<DropdownMenu.Item variant="destructive" onclick={ondelete}>
						<Trash2Icon />{m.delete()}
					</DropdownMenu.Item>
				{/if}
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	{/if}
</div>
