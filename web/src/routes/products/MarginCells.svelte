<script lang="ts">
	import * as Table from '#lib/components/ui/table/index.js';
	import type { VersionFigures, VariantFigures } from './products.js';
	import FigureValue from './FigureValue.svelte';
	let { figures, list = false }: { figures?: VersionFigures | VariantFigures; list?: boolean } =
		$props();
</script>

<Table.Cell class={list ? 'hidden text-right xl:table-cell' : 'text-right'}>
	<FigureValue
		value={figures?.direct_margin}
		incomplete={figures?.complete === false}
		lowestOnly={list}
	/>
</Table.Cell>
<Table.Cell class={list ? 'hidden text-right xl:table-cell' : 'text-right'}>
	<FigureValue
		value={figures?.reseller_margin}
		incomplete={figures?.complete === false}
		lowestOnly={list}
	/>
</Table.Cell>
