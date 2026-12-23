<script lang="ts">
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import BoxesIcon from '@lucide/svelte/icons/boxes';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import LampIcon from '@lucide/svelte/icons/lamp';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';

	const navigation = [
		{ href: resolve('/machines'), label: m.nav_machines, icon: PrinterIcon },
		{ href: resolve('/components'), label: m.nav_components, icon: BoxesIcon },
		{ href: resolve('/products'), label: m.nav_products, icon: LampIcon },
		{ href: resolve('/accounting'), label: m.accounting, icon: BookOpenIcon },
		{ href: resolve('/invoices'), label: m.invoices, icon: FileTextIcon },
		{ href: resolve('/declarations'), label: m.declarations, icon: ClipboardListIcon }
	];
	const libraryAndSettings = [
		{ href: resolve('/files'), label: m.nav_files, icon: FolderOpenIcon },
		{ href: resolve('/settings'), label: m.nav_settings, icon: SettingsIcon }
	];
</script>

<Sidebar.Root collapsible="icon">
	<Sidebar.Header>
		<span
			class="px-2 py-1.5 text-sm font-semibold tracking-tight group-data-[collapsible=icon]:hidden"
		>
			{m.app_name()}
		</span>
	</Sidebar.Header>

	<Sidebar.Content>
		<Sidebar.Group>
			<Sidebar.GroupLabel>{m.nav_workshop()}</Sidebar.GroupLabel>
			<Sidebar.Menu>
				{#each navigation as item (item.href)}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton
							isActive={page.url.pathname.startsWith(item.href)}
							tooltipContent={item.label()}
						>
							{#snippet child({ props })}
								<a href={item.href} {...props}>
									<item.icon />
									<span>{item.label()}</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/each}
			</Sidebar.Menu>
		</Sidebar.Group>
	</Sidebar.Content>

	<Sidebar.Footer>
		<Sidebar.Menu>
			{#each libraryAndSettings as item (item.href)}
				<Sidebar.MenuItem>
					<Sidebar.MenuButton
						isActive={page.url.pathname.startsWith(item.href)}
						tooltipContent={item.label()}
					>
						{#snippet child({ props })}
							<a href={item.href} {...props}>
								<item.icon />
								<span>{item.label()}</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
			{/each}
		</Sidebar.Menu>

		<Sidebar.Separator class="mx-0" />

		<p
			class="overflow-hidden px-2 pb-1 text-xs whitespace-nowrap text-muted-foreground group-data-[collapsible=icon]:hidden"
		>
			<span class="tabular-nums">{__APP_VERSION__}</span> · © {new Date().getFullYear()}
			{m.app_name()}
		</p>
	</Sidebar.Footer>
</Sidebar.Root>
