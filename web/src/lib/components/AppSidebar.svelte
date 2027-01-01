<script lang="ts">
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import BoxesIcon from '@lucide/svelte/icons/boxes';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import LampIcon from '@lucide/svelte/icons/lamp';
	import PackageIcon from '@lucide/svelte/icons/package';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import WalletIcon from '@lucide/svelte/icons/wallet';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';

	const workshop = [
		{ href: resolve('/machines'), label: m.nav_machines, icon: PrinterIcon },
		{ href: resolve('/components'), label: m.nav_components, icon: BoxesIcon },
		{ href: resolve('/products'), label: m.nav_products, icon: LampIcon }
	];
	const operations = [{ href: resolve('/stock'), label: m.stock, icon: PackageIcon }];
	const finance = [
		{ href: resolve('/accounting'), label: m.accounting, icon: BookOpenIcon },
		{ href: resolve('/declarations'), label: m.declarations, icon: ClipboardListIcon },
		{ href: resolve('/bank'), label: m.bank, icon: WalletIcon }
	];
	const libraryAndSettings = [
		{ href: resolve('/files'), label: m.nav_files, icon: FolderOpenIcon },
		{ href: resolve('/settings'), label: m.nav_settings, icon: SettingsIcon }
	];
</script>

{#snippet menu(items: typeof workshop)}
	<Sidebar.Menu>
		{#each items as item (item.href)}
			<Sidebar.MenuItem>
				<Sidebar.MenuButton
					isActive={(page.shallow?.url ?? page.url).pathname.startsWith(item.href) ||
						(item.href === resolve('/accounting') &&
							page.url.pathname.startsWith(resolve('/invoices')))}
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
{/snippet}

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
			{@render menu(workshop)}
		</Sidebar.Group>
		<Sidebar.Group>
			<Sidebar.GroupLabel>{m.nav_operations()}</Sidebar.GroupLabel>
			{@render menu(operations)}
		</Sidebar.Group>
		<Sidebar.Group>
			<Sidebar.GroupLabel>{m.nav_finance()}</Sidebar.GroupLabel>
			{@render menu(finance)}
		</Sidebar.Group>
	</Sidebar.Content>

	<Sidebar.Footer>
		{@render menu(libraryAndSettings)}

		<Sidebar.Separator class="mx-0" />

		<p
			class="overflow-hidden px-2 pb-1 text-xs whitespace-nowrap text-muted-foreground group-data-[collapsible=icon]:hidden"
		>
			<span class="tabular-nums">{__APP_VERSION__}</span> · © {new Date().getFullYear()}
			{m.app_name()}
		</p>
	</Sidebar.Footer>
</Sidebar.Root>
