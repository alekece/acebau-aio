<script lang="ts">
	import * as Table from '#lib/components/ui/table/index.js';
	import type { VersionFigures, VariantFigures } from './products.js';
	import FigureValue from './FigureValue.svelte';
	let {
		figures,
		list = false,
		hidden
	}: {
		figures?: VersionFigures | VariantFigures;
		list?: boolean;
		hidden?: ReadonlySet<string>;
	} = $props();
</script>

{#if !hidden?.has('direct')}
	<Table.Cell class="text-right">
		<FigureValue
			value={figures?.direct_margin}
			incomplete={figures?.complete === false}
			lowestOnly={list}
		/>
	</Table.Cell>
{/if}
{#if !hidden?.has('reseller')}
	<Table.Cell class="text-right">
		<FigureValue
			value={figures?.reseller_margin}
			incomplete={figures?.complete === false}
			lowestOnly={list}
		/>
	</Table.Cell>
{/if}
