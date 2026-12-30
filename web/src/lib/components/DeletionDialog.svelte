<script lang="ts">
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import Hint from '#lib/components/Hint.svelte';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { itemPage, kindLabel, type Replacement, type Successor } from '#lib/deletion.js';
	import { m } from '#lib/paraglide/messages.js';

	type DeletionImpact = components['schemas']['DeletionImpact'];
	type Item = components['schemas']['Item'];

	/** How long the confirmed deletion stays visible before the dialog closes. */
	const CLOSE_DELAY = 700;

	let {
		open = $bindable(false),
		title,
		impact,
		replacements = () => Promise.resolve([]),
		successor,
		create,
		action
	}: {
		open?: boolean;
		title: string;
		/** Reads what the deletion touches. */
		impact: () => Promise<DeletionImpact[]>;
		/** Reads the items that can replace the deleted one; without it, the deletion offers no replacement. */
		replacements?: () => Promise<Replacement[]>;
		/**
		 * When set, one of the remaining replacements must be chosen whenever any exist, even without replaceable
		 * impact rows.
		 */
		successor?: Successor;
		/**
		 * Adds a replacement named `name`; with it, a required replacement can be typed as a new name, added when the
		 * deletion is confirmed.
		 */
		create?: (name: string) => Promise<Replacement>;
		/** Deletes the item, the items referring to it moved to the replacement when one is given. */
		action: (replacementId: number | undefined) => Promise<unknown>;
	} = $props();

	let rows = $state<DeletionImpact[]>();
	let options = $state<Replacement[]>([]);
	// The picked replacement's identifier, or '' for none.
	let chosen = $state('');
	// The name of a new replacement to add when the deletion is confirmed.
	let newName = $state<string>();
	// Why the last read failed, and why the deletion was refused.
	let readError = $state<string>();
	let refusal = $state<string>();
	// The items the refused replacement conflicts with, as `kind-id`.
	const conflicts = new SvelteSet<string>();
	const expanded = new SvelteSet<string>();

	const replacement = $derived(options.find((option) => String(option.id) === chosen));
	const needsSuccessor = $derived(successor !== undefined && options.length > 0);
	const replaceable = $derived(
		needsSuccessor || (options.length > 0 && (rows ?? []).some((row) => row.field))
	);
	// Some items are kept only when a replacement takes the deleted item's place in them.
	const rowRequired = $derived((rows ?? []).some((row) => row.effect === 'replacement_required'));
	const required = $derived(rowRequired || needsSuccessor);
	// With `create`, the replacement can also be a new one, typed in the field.
	const creatable = $derived(create !== undefined && (rows ?? []).some((row) => row.field));
	const replacing = $derived(replacement !== undefined || newName !== undefined);
	const pickerLabel = $derived(successor?.label ?? m.deletion_replacement());

	let reads = 0;
	let session = 0;
	let closeTimer: ReturnType<typeof setTimeout> | undefined;

	// Each opening reads the list afresh; closing drops what an earlier opening reads or deletes late.
	$effect(() => {
		if (!open) {
			clearTimeout(closeTimer);
			session += 1;
			reads += 1;
			return;
		}

		untrack(() => {
			rows = undefined;
			options = [];
			chosen = '';
			newName = undefined;
			readError = undefined;
			refusal = undefined;
			conflicts.clear();
			expanded.clear();
			void read();
		});
	});

	/** Reads the list and the replacements again; a read answering after a newer one is ignored. */
	async function read() {
		const started = ++reads;

		try {
			const [touched, others] = await Promise.all([impact(), replacements()]);

			if (started !== reads) return;

			rows = touched;
			options = others;
			readError = undefined;
			if (!others.some((option) => String(option.id) === chosen)) {
				const fallback = successor?.default(others);

				chosen = fallback ? String(fallback.id) : '';
			}
		} catch (error) {
			if (started === reads) readError = ApiError.message(error);
		}
	}

	function keyOf(item: Item) {
		return `${item.kind}-${item.id}`;
	}

	function moves(row: DeletionImpact) {
		return replacing && row.field !== undefined && !conflicts.has(keyOf(row));
	}

	/** Why the deletion was refused; a refused replacement's reason leaves out the items, which turn red in the list. */
	function refusalOf(error: unknown) {
		if (error instanceof ApiError && error.code === 'replacement_duplicates')
			return m.deletion_replacement_duplicates();
		if (error instanceof ApiError && error.code === 'replacement_unit_mismatch')
			return m.deletion_replacement_unit_mismatch();

		return ApiError.message(error);
	}

	/** Forgets the last refusal and the items it conflicted with. */
	function dropRefusal() {
		refusal = undefined;
		conflicts.clear();
	}

	async function confirm() {
		const started = session;

		dropRefusal();

		try {
			if (newName !== undefined && create) {
				const added = await create(newName);

				// A retry after a refused deletion picks the added replacement rather than adding it again.
				options = [...options, added];
				chosen = String(added.id);
				newName = undefined;
			}

			await action(replacement?.id);
		} catch (error) {
			if (started !== session) throw error;

			if (error instanceof ApiError && error.code === 'unknown_reference') {
				refusal = m.deletion_replacement_gone();
				void read();
			} else {
				refusal = refusalOf(error);
				if (error instanceof ApiError) for (const item of error.items) conflicts.add(keyOf(item));
			}

			throw error;
		}

		if (started === session) closeTimer = setTimeout(() => (open = false), CLOSE_DELAY);
	}
</script>

<svelte:window onfocus={() => open && void read()} />

<AlertDialog.Root bind:open>
	<AlertDialog.Content
		class="data-[size=default]:max-w-[calc(100%-2rem)] data-[size=default]:sm:max-w-3xl"
	>
		<AlertDialog.Header>
			<AlertDialog.Title class="flex items-center gap-1.5">
				{title}
				{#if rows?.length}<Hint hint={m.deletion_hint()} />{/if}
			</AlertDialog.Title>
			<AlertDialog.Description>
				{rows?.length ? m.deletion_description_impact() : m.deletion_description()}
			</AlertDialog.Description>
		</AlertDialog.Header>

		{#if refusal ?? readError}
			<Alert.Root variant="destructive">
				<CircleAlertIcon />
				<Alert.Description>{refusal ?? readError}</Alert.Description>
			</Alert.Root>
		{/if}

		{#if rows?.length}
			<ScrollArea
				class="min-w-0 rounded-md border [&_[data-slot=table-container]]:overflow-visible [&>[data-slot=scroll-area-viewport]]:max-h-96"
			>
				<Table.Root class="table-fixed">
					<Table.Header class="sticky top-0 z-10 bg-popover">
						<Table.Row class="hover:bg-transparent">
							<Table.Head class="w-10"></Table.Head>
							<Table.Head class="w-40">{m.deletion_kind()}</Table.Head>
							<Table.Head>{m.deletion_item()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each rows as row (row.kind + row.id)}
							{const key = $derived(keyOf(row))}
							{const conflicting = $derived(conflicts.has(key))}
							{const kept = $derived(moves(row))}
							{const deleted = $derived(row.effect === 'deleted' && !kept && !conflicting)}
							{const taken = $derived(deleted ? row.takes : [])}
							<Table.Row>
								<Table.Cell>
									{#if taken.length > 0}
										<ExpandButton
											bind:open={
												() => expanded.has(key),
												(shown) => (shown ? expanded.add(key) : expanded.delete(key))
											}
											label={m.deletion_show_cascade({ name: row.label })}
										/>
									{/if}
								</Table.Cell>
								<Table.Cell
									class="truncate {conflicting ? 'text-destructive' : 'text-muted-foreground'}"
								>
									{kindLabel(row.kind)}
								</Table.Cell>
								<Table.Cell>
									<span class="flex items-center gap-1">
										{@render link(
											row,
											`font-medium ${deleted ? 'text-muted-foreground line-through' : ''} ${conflicting ? 'text-destructive' : ''}`
										)}
										{#if taken.length > 0}
											<span class="ml-1 shrink-0 text-xs text-muted-foreground">
												{taken.length === 1
													? m.deletion_cascade_one()
													: m.deletion_cascade_other({ count: taken.length })}
											</span>
										{/if}
									</span>
								</Table.Cell>
							</Table.Row>
							{#if expanded.has(key)}
								{#each taken as item (item.kind + item.id)}
									<Table.Row class="text-muted-foreground hover:bg-transparent">
										<Table.Cell></Table.Cell>
										<Table.Cell class="truncate py-1.5 pl-6 text-xs">
											{kindLabel(item.kind)}
										</Table.Cell>
										<Table.Cell class="py-1.5 pl-6">
											{@render link(item, 'line-through')}
										</Table.Cell>
									</Table.Row>
								{/each}
							{/if}
						{/each}
					</Table.Body>
				</Table.Root>
			</ScrollArea>
		{/if}

		{#if rowRequired && options.length === 0 && !creatable}
			<Alert.Root variant="destructive">
				<CircleAlertIcon />
				<Alert.Description>{m.deletion_replacement_unavailable()}</Alert.Description>
			</Alert.Root>
		{:else if creatable || replaceable}
			<div class="flex min-w-0 flex-wrap items-center gap-3">
				<Field.Label for="deletion-replacement" {required}>{pickerLabel}</Field.Label>
				<div class="min-w-0 grow basis-56">
					{#if creatable}
						<CreatableCombobox
							id="deletion-replacement"
							{required}
							bind:value={
								() => replacement?.label ?? newName ?? '',
								(name) => {
									const existing = options.find((option) => option.label === name);

									chosen = existing ? String(existing.id) : '';
									newName = existing || name === m.deletion_no_replacement() ? undefined : name;
									dropRefusal();
								}
							}
							options={[
								...(required ? [] : [m.deletion_no_replacement()]),
								...options.map((option) => option.label)
							]}
							placeholder={required ? m.deletion_choose_replacement() : m.deletion_no_replacement()}
							oncreate={(name: string) => (newName = name)}
						/>
					{:else}
						<Select.Root type="single" bind:value={chosen} onValueChange={dropRefusal}>
							<Select.Trigger
								id="deletion-replacement"
								class="w-full"
								aria-required={required || undefined}
								aria-invalid={refusal !== undefined || undefined}
							>
								<span class="truncate">
									{replacement?.label ??
										(required ? m.deletion_choose_replacement() : m.deletion_no_replacement())}
								</span>
							</Select.Trigger>
							<Select.Content>
								{#if !required}
									<Select.Item value="" label={m.deletion_no_replacement()} />
								{/if}
								{#each options as option (option.id)}
									<Select.Item value={String(option.id)} label={option.label} />
								{/each}
							</Select.Content>
						</Select.Root>
					{/if}
				</div>
			</div>
		{/if}

		<AlertDialog.Footer>
			<AlertDialog.Cancel>{m.cancel()}</AlertDialog.Cancel>
			<ActionButton
				variant="destructive"
				action={confirm}
				disabled={rows === undefined || (required && !replacing)}
			>
				{m.delete()}
			</ActionButton>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

<!-- The item's page opens in a new tab, so the confirmation stays open and reads the list again on return. -->
{#snippet link(item: Item, classes: string)}
	<!-- eslint-disable svelte/no-navigation-without-resolve -->
	<a
		href={itemPage(item)}
		target="_blank"
		rel="noopener"
		class="truncate rounded-sm outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50 {classes}"
	>
		{item.label}
	</a>
	<!-- eslint-enable svelte/no-navigation-without-resolve -->
{/snippet}
