<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import IconButton from '#lib/components/IconButton.svelte';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { Invoice } from './invoices.js';

	let {
		lines = $bindable(),
		open = $bindable(true)
	}: { open?: boolean; lines: Invoice['issued']['lines'] } = $props();
</script>

<Section title={m.receipt_lines()} collapsible bind:open id="invoice-lines">
	<Table.Root>
		<Table.Header>
			<Table.Row class="bg-muted/50">
				<Table.Head class="w-1/2">{m.receipt_description()}</Table.Head>
				<Table.Head>{m.receipt_net()}</Table.Head><Table.Head>
					{m.settings_vat()}
				</Table.Head><Table.Head><span class="sr-only">{m.row_actions()}</span></Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			<Table.Row>
				<Table.Cell colspan={4}>
					<Button
						type="button"
						variant="ghost"
						size="sm"
						onclick={() => lines.unshift({ description: '', net: '', vat: '' })}
					>
						<PlusIcon />{m.invoice_line()}
					</Button>
				</Table.Cell>
			</Table.Row>
			{#each lines as line, i (line)}
				<Table.Row>
					<Table.Cell class="pr-1">
						<Input aria-label={m.receipt_description()} required bind:value={line.description} />
					</Table.Cell>
					{#each ['net', 'vat'] as const as key (key)}
						<Table.Cell class="px-1">
							<InputGroup.Root class="min-w-20">
								<InputGroup.Input
									aria-label={key === 'net' ? m.receipt_net() : m.settings_vat()}
									required
									inputmode="decimal"
									bind:value={line[key]}
								/><InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
							</InputGroup.Root>
						</Table.Cell>
					{/each}
					<Table.Cell class="pl-1 text-right">
						<IconButton
							type="button"
							label={m.invoice_remove({ number: i + 1 })}
							tone="destructive"
							onclick={() => lines.splice(i, 1)}
						>
							<TrashIcon />
						</IconButton>
					</Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
	</Table.Root>
</Section>
