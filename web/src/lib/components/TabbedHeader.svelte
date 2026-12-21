<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { UrlTab } from '#lib/url-tab.svelte.js';

	let {
		title,
		href,
		tab,
		children
	}: {
		title: string;
		/** The page's address, made with resolve(). */
		href: string;
		tab: UrlTab<string>;
		/** Shown after the trail, such as the save status. */
		children?: Snippet;
	} = $props();
</script>

<!-- A page with tabs shows the open one in its trail, as a page further down would. -->
<header class="flex h-12 items-center gap-2 border-b px-4">
	<h1 class="sr-only">{title} — {tab.label}</h1>
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<!-- The page is already open: its link only goes back to the first tab. -->
				<Breadcrumb.Link
					{href}
					onclick={(event: MouseEvent) => {
						event.preventDefault();
						tab.open(tab.first);
					}}
				>
					{title}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{tab.label}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
	{@render children?.()}
</header>
