<script lang="ts">
	import BoxesIcon from '@lucide/svelte/icons/boxes';
	import LampIcon from '@lucide/svelte/icons/lamp';
	import LanguagesIcon from '@lucide/svelte/icons/languages';
	import MonitorIcon from '@lucide/svelte/icons/monitor';
	import MoonIcon from '@lucide/svelte/icons/moon';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import SunIcon from '@lucide/svelte/icons/sun';
	import { resetMode, setMode } from 'mode-watcher';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale, locales, setLocale } from '#lib/paraglide/runtime.js';

	const navigation = [
		{ href: resolve('/machines'), label: m.nav_machines, icon: PrinterIcon },
		{ href: resolve('/components'), label: m.nav_components, icon: BoxesIcon },
		{ href: resolve('/products'), label: m.nav_products, icon: LampIcon }
	];
	const languageNames: Record<string, string> = { fr: 'Français', en: 'English' };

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
			<Sidebar.MenuItem>
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<Sidebar.MenuButton {...props} tooltipContent={m.theme_toggle()}>
								<SunIcon class="dark:hidden" />
								<MoonIcon class="hidden dark:block" />
								<span>{m.theme_toggle()}</span>
							</Sidebar.MenuButton>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content side="right" align="end">
						<DropdownMenu.Item onclick={() => setMode('light')}>
							<SunIcon />{m.theme_light()}
						</DropdownMenu.Item>
						<DropdownMenu.Item onclick={() => setMode('dark')}>
							<MoonIcon />{m.theme_dark()}
						</DropdownMenu.Item>
						<DropdownMenu.Item onclick={() => resetMode()}>
							<MonitorIcon />{m.theme_system()}
						</DropdownMenu.Item>
					</DropdownMenu.Content>
				</DropdownMenu.Root>
			</Sidebar.MenuItem>

			<Sidebar.MenuItem>
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<Sidebar.MenuButton {...props} tooltipContent={m.language()}>
								<LanguagesIcon />
								<span>{languageNames[getLocale()]}</span>
							</Sidebar.MenuButton>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content side="right" align="end">
						{#each locales as locale (locale)}
							<DropdownMenu.Item onclick={() => setLocale(locale)}>
								{languageNames[locale]}
							</DropdownMenu.Item>
						{/each}
					</DropdownMenu.Content>
				</DropdownMenu.Root>
			</Sidebar.MenuItem>
		</Sidebar.Menu>

		<Sidebar.Separator class="mx-0" />

		<p
			class="flex items-center gap-2 overflow-hidden px-2 text-xs whitespace-nowrap text-muted-foreground group-data-[collapsible=icon]:hidden"
		>
			{#await health}
				<span class="size-1.5 rounded-full bg-muted-foreground/50"></span>…
			{:then { error, response }}
				{#if response.status === 204}
					<span class="size-1.5 rounded-full bg-success"></span>{m.api_available()}
				{:else if error?.code === 'unavailable'}
					<span class="size-1.5 rounded-full bg-warning"></span>{m.api_unavailable()}
				{:else}
					<span class="size-1.5 rounded-full bg-destructive"></span>{m.api_unreachable()}
				{/if}
			{:catch}
				<span class="size-1.5 rounded-full bg-destructive"></span>{m.api_unreachable()}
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
