<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	let { lines }: { lines: components['schemas']['InvoiceLine'][] } = $props();
</script>

<Table.Root>
	<Table.Header>
		<Table.Row>
			<Table.Head>{m.receipt_description()}</Table.Head><Table.Head class="text-right">
				{m.receipt_net()}
			</Table.Head><Table.Head class="text-right">{m.settings_vat()}</Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each lines as line, i (i)}
			<Table.Row>
				<Table.Cell class="wrap-anywhere whitespace-normal">
					{line.description}
				</Table.Cell><Table.Cell class="text-right tabular-nums">
					{money(line.net)}
				</Table.Cell><Table.Cell class="text-right tabular-nums">
					{money(line.vat)}
				</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
