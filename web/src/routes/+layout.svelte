<script lang="ts">
	import { ModeWatcher } from 'mode-watcher';

	import favicon from '#lib/assets/favicon.svg';
	import AppSidebar from '#lib/components/AppSidebar.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { Toaster } from '#lib/components/ui/sonner/index.js';
	import { language } from '#lib/language.svelte.js';
	import type { LayoutProps } from './$types';
	import './layout.css';

	let { children }: LayoutProps = $props();

	$effect(() => {
		document.documentElement.lang = language.current;
	});
</script>

<svelte:head>
	<link rel="icon" href={favicon} />
</svelte:head>

<ModeWatcher />
<Toaster position="bottom-right" />

<!-- A new language redraws everything, as the messages and number formats are read when drawn. -->
{#key language.current}
	<Sidebar.Provider>
		<AppSidebar />
		<Sidebar.Inset class="min-w-0">
			{@render children()}
		</Sidebar.Inset>
	</Sidebar.Provider>
{/key}
