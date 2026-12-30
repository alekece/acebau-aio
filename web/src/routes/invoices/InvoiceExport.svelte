<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import * as Menu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import { onMount, untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { today } from './invoices.js';
	let { onclose, collected }: { onclose: () => void; collected: string } = $props();
	let downloading = $state(false);
	let error = $state('');
	const period = untrack(() => /^(\d{4})(?:-(0[1-9]|1[0-2]))?$/.exec(collected));
	let year = $state(period?.[1] ?? '');
	let dates = $state.raw<string[]>();
	let months = $state<number[]>(period?.[2] ? [Number(period[2])] : []);
	const years = $derived(
		[...new Set([today().slice(0, 4), ...(dates ?? []).map((d) => d.slice(0, 4))])].sort().reverse()
	);
	const count = $derived(
		dates?.filter(
			(date) =>
				date.startsWith(year) && (!months.length || months.includes(Number(date.slice(5, 7))))
		).length
	);
	const fmt = $derived(new Intl.DateTimeFormat(getLocale(), { month: 'long' }));
	onMount(() => {
		const controller = new AbortController();
		ApiError.unwrap(api.GET('/api/receipts', { signal: controller.signal })).then(
			(book) => (dates = book.page.records.map((r) => r.collection_date)),
			(reason: unknown) => (error = ApiError.message(reason))
		);
		return () => controller.abort();
	});
	async function download() {
		if (downloading) return;
		downloading = true;
		error = '';
		const query = {
			from: year ? year + '-01-01' : undefined,
			to: year ? year + '-12-31' : undefined,
			months: months.length ? months.toSorted((a, b) => a - b).join(',') : undefined
		};
		try {
			const file = await ApiError.unwrap(
				api.GET('/api/receipts/export', { params: { query }, parseAs: 'blob' })
			);
			const link = document.createElement('a');
			link.download = m.invoice_export_filename();
			link.href = URL.createObjectURL(file);
			link.click();
			setTimeout(() => URL.revokeObjectURL(link.href), 30000);
			onclose();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			downloading = false;
		}
	}
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !downloading) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-lg">
		<Dialog.Header>
			<Dialog.Title>{m.invoice_export()}</Dialog.Title>
			<Dialog.Description>{m.invoice_export_description()}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body class="grid gap-4">
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="book-year">{m.declaration_year()}</Field.Label>
					<Select.Root type="single" bind:value={year}>
						<Select.Trigger id="book-year" aria-label={m.declaration_year()} class="w-full">
							{year || m.invoice_all_years()}
						</Select.Trigger>
						<Select.Content>
							<Select.Item value="" label={m.invoice_all_years()} />
							{#each years as value (value)}<Select.Item {value} label={value} />{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
				<Field.Field>
					<Field.Label for="book-month">{m.declaration_month()}</Field.Label>
					<Menu.Root>
						<Menu.Trigger>
							{#snippet child({ props })}
								<Button
									{...props}
									id="book-month"
									variant="outline"
									class="w-full justify-between font-normal"
									aria-label={m.declaration_month()}
								>
									<span class="truncate first-letter:uppercase">
										{!months.length
											? m.invoice_all_months()
											: months.length === 1
												? fmt.format(new Date(2000, months[0] - 1, 1))
												: m.invoice_months({ count: months.length })}
									</span>
									<ChevronDown />
								</Button>
							{/snippet}
						</Menu.Trigger>
						<Menu.Content align="start" class="max-h-72 w-48">
							<Menu.CheckboxItem checked={!months.length} onCheckedChange={() => (months = [])}>
								{m.invoice_all_months()}
							</Menu.CheckboxItem>
							<Menu.Separator />
							{#each Array.from({ length: 12 }, (_, i) => i + 1) as month (month)}
								<Menu.CheckboxItem
									class="capitalize"
									checked={months.includes(month)}
									onCheckedChange={(v) =>
										(months = v
											? [...months, month].sort((a, b) => a - b)
											: months.filter((v) => v !== month))}
								>
									{fmt.format(new Date(2000, month - 1, 1))}
								</Menu.CheckboxItem>
							{/each}
						</Menu.Content>
					</Menu.Root>
				</Field.Field>
			</div>
			{#if count !== undefined}<p class="text-sm text-muted-foreground" role="status">
					{count === 1
						? m.overview_receipts_one({ count })
						: m.overview_receipts_other({ count })}{#if months.length > 1}
						{' · ' + months.map((v) => fmt.format(new Date(2000, v - 1, 1))).join(', ')}{/if}
				</p>{/if}
			{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" onclick={onclose} disabled={downloading}>
				{m.cancel()}
			</Button><Button disabled={downloading || !count} onclick={download}>
				<DownloadIcon />{m.invoice_export_download()}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
