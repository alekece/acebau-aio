<script lang="ts">
	import BoxesIcon from '@lucide/svelte/icons/boxes';
	import FolderOpenIcon from '@lucide/svelte/icons/folder-open';
	import LampIcon from '@lucide/svelte/icons/lamp';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import SettingsIcon from '@lucide/svelte/icons/settings';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';

	const navigation = [
		{ href: resolve('/machines'), label: m.nav_machines, icon: PrinterIcon },
		{ href: resolve('/components'), label: m.nav_components, icon: BoxesIcon },
		{ href: resolve('/products'), label: m.nav_products, icon: LampIcon },
		...(import.meta.env.DEV
			? [{ href: resolve('/files'), label: m.file_library_title, icon: FolderOpenIcon }]
			: [])
	];

	const health = api.GET('/api/health');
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
			<Sidebar.MenuItem>
				<Sidebar.MenuButton
					isActive={page.url.pathname.startsWith(resolve('/settings'))}
					tooltipContent={m.nav_settings()}
				>
					{#snippet child({ props })}
						<a href={resolve('/settings')} {...props}>
							<SettingsIcon />
							<span>{m.nav_settings()}</span>
						</a>
					{/snippet}
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>

		<Sidebar.Separator class="mx-0" />

		<p
			class="flex items-center gap-2 overflow-hidden px-2 text-xs whitespace-nowrap text-muted-foreground group-data-[collapsible=icon]:hidden"
		>
			{#await health}
				<SwatchDot class="size-1.5 border-0 bg-muted-foreground/50" />…
			{:then { error, response }}
				{#if response.status === 204}
					<SwatchDot class="size-1.5 border-0 bg-success" />{m.api_available()}
				{:else if error?.code === 'unavailable'}
					<SwatchDot class="size-1.5 border-0 bg-warning" />{m.api_unavailable()}
				{:else}
					<SwatchDot class="size-1.5 border-0 bg-destructive" />{m.api_unreachable()}
				{/if}
			{:catch}
				<SwatchDot class="size-1.5 border-0 bg-destructive" />{m.api_unreachable()}
			{/await}
		</p>
		<p
			class="overflow-hidden px-2 pb-1 text-xs whitespace-nowrap text-muted-foreground group-data-[collapsible=icon]:hidden"
		>
			<span class="tabular-nums">{__APP_VERSION__}</span> · © {new Date().getFullYear()}
			{m.app_name()}
		</p>
	</Sidebar.Footer>
</Sidebar.Root>
