<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		href,
		onduplicate,
		ondelete
	}: {
		/** The item's own page, for items too rich for a side panel. */
		href?: string;
		ondelete: () => void;
		onduplicate?: () => void;
	} = $props();
</script>

<div class="flex justify-end">
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="ghost" size="icon-sm" aria-label={m.row_actions()}>
					<EllipsisIcon />
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end" class="w-auto">
			{#if href}
				<DropdownMenu.Item>
					{#snippet child({ props })}
						<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- callers pass a resolved path. -->
						<a {...props} {href}><EyeIcon />{m.open()}</a>
					{/snippet}
				</DropdownMenu.Item>
			{/if}
			{#if onduplicate}
				<DropdownMenu.Item onclick={onduplicate}><CopyIcon />{m.duplicate()}</DropdownMenu.Item>
			{/if}
			<DropdownMenu.Separator />
			<DropdownMenu.Item variant="destructive" onclick={ondelete}>
				<Trash2Icon />{m.delete()}
			</DropdownMenu.Item>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
</div>
