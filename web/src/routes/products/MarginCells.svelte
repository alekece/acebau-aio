<script lang="ts">
	import * as Table from '#lib/components/ui/table/index.js';
	import { display } from '#lib/display.svelte.js';
	import type { VersionFigures, VariantFigures } from './products.js';
	import FigureValue from './FigureValue.svelte';
	let { figures, list = false }: { figures?: VersionFigures | VariantFigures; list?: boolean } =
		$props();
</script>

<Table.Cell class={list ? 'hidden text-right xl:table-cell' : 'text-right'}>
	<FigureValue
		value={figures?.direct_margin}
		target={display.direct_target_margin}
		unpriced={figures?.unpriced_lines}
		lowestOnly={list}
	/>
</Table.Cell>
<Table.Cell class={list ? 'hidden text-right xl:table-cell' : 'text-right'}>
	<FigureValue
		value={figures?.reseller_margin}
		target={display.reseller_target_margin}
		unpriced={figures?.unpriced_lines}
		lowestOnly={list}
	/>
</Table.Cell>
