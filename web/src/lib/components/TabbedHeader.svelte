<script lang="ts">
	import type { Autosave } from '#lib/autosave.svelte.js';
	import PageHeader from '#lib/components/PageHeader.svelte';

	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import type { UrlTab } from '#lib/url-tab.svelte.js';

	let {
		title,
		href,
		tab,
		autosave,
		saveError
	}: {
		title: string;
		/** The page's address, made with resolve(). */
		href: string;
		tab: UrlTab<string>;
		autosave?: Autosave;
		saveError?: string;
	} = $props();
</script>

<!-- A page with tabs shows the open one in its trail, as a page further down would. -->
<PageHeader {autosave} {saveError}>
	<h1 class="sr-only">{title} — {tab.label}</h1>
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
</PageHeader>
