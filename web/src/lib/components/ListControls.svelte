<script lang="ts">
	import Columns3Icon from '@lucide/svelte/icons/columns-3';
	import SlidersHorizontalIcon from '@lucide/svelte/icons/sliders-horizontal';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	let {
		view,
		columns,
		filters = {},
		active,
		children,
		onreset
	}: {
		view: Pick<
			TableView<unknown>,
			'sort' | 'hidden' | 'matching' | 'filters' | 'choices' | 'filter' | 'resetFilters'
		>;
		/** Optional columns, keyed by their sort key. */
		columns: Record<string, string>;
		/** Columns whose values can narrow the list. */
		filters?: Record<string, string>;
		/** How many custom filters are set, when the list supplies its own controls. */
		active?: number;
		children?: Snippet;
		onreset?: () => void;
	} = $props();

	const count = $derived(view.matching.length);
	const applied = $derived(active ?? Object.keys(view.filters).length);

	function show(key: string, visible: boolean) {
		if (visible) view.hidden.delete(key);
		else {
			view.hidden.add(key);
			if (view.sort?.column === key) view.sort = null;
		}
	}

	function reset() {
		view.resetFilters();
		onreset?.();
	}
</script>

{#if Object.keys(columns).length}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="outline" aria-label={m.list_columns()} title={m.list_columns()}>
					<Columns3Icon /><span class="max-sm:sr-only">{m.list_columns()}</span>
				</Button>
			{/snippet}
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="start" class="w-max max-w-[calc(100vw-1rem)]">
			{#each Object.entries(columns) as [key, label] (key)}
				<DropdownMenu.CheckboxItem
					checked={!view.hidden.has(key)}
					onCheckedChange={(checked: boolean) => show(key, checked)}
				>
					{label}
				</DropdownMenu.CheckboxItem>
			{/each}
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{/if}

{#if children || Object.keys(filters).length}
	<Popover.Root>
		<Popover.Trigger>
			{#snippet child({ props })}
				<Button {...props} variant="outline">
					<SlidersHorizontalIcon />{m.list_filters()}
					{#if applied}
						<span class="rounded-sm bg-muted px-1.5 text-xs tabular-nums">{applied}</span>
					{/if}
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Content
			align="start"
			collisionPadding={8}
			aria-label={m.list_filters()}
			class="max-h-(--bits-popover-content-available-height) w-max max-w-[calc(100vw-1rem)] gap-3 overflow-y-auto wrap-anywhere"
		>
			<div class="flex items-center justify-between">
				<Popover.Title>{m.list_filters()}</Popover.Title>
				<Popover.Close>
					{#snippet child({ props })}
						<Button
							{...props}
							variant="ghost"
							size="icon-sm"
							aria-label={m.close()}
							title={m.close()}
						>
							<XIcon />
						</Button>
					{/snippet}
				</Popover.Close>
			</div>
			{#each Object.entries(filters) as [key, label] (key)}
				<div class="grid gap-1.5">
					<span class="text-xs font-medium">{label}</span>
					<Select.Root
						type="single"
						value={view.filters[key] ?? ''}
						onValueChange={(value: string) => view.filter(key, value)}
					>
						<Select.Trigger class="w-full min-w-0" aria-label={label}>
							<span class="truncate">{view.filters[key] || m.list_all()}</span>
						</Select.Trigger>
						<Select.Content>
							<Select.Item value="" label={m.list_all()} />
							{#each view.choices(key) as choice (choice)}
								<Select.Item value={choice} label={choice} />
							{/each}
						</Select.Content>
					</Select.Root>
				</div>
			{/each}
			{@render children?.()}
			<div class="flex items-center justify-between gap-3 border-t pt-3">
				<output class="text-xs text-muted-foreground" aria-live="polite">
					{count === 0
						? m.search_no_results()
						: count === 1
							? m.list_results_one({ count })
							: m.list_results_other({ count })}
				</output>
				<Button size="sm" variant="outline" onclick={reset}>{m.list_reset()}</Button>
			</div>
		</Popover.Content>
	</Popover.Root>
{/if}
