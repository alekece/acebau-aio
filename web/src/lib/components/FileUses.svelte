<script lang="ts">
	import * as Table from '#lib/components/ui/table/index.js';
	import { fileUseHref, fileUseKey, fileUseLabel, type FileUse } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let { uses }: { uses: readonly FileUse[] } = $props();
</script>

{#if uses.length}
	<div class="max-h-60 overflow-auto rounded-md border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>{m.file_library_entity()}</Table.Head>
					<Table.Head>{m.file_library_used_as()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each uses as use (fileUseKey(use))}
					<Table.Row>
						<Table.Cell class="wrap-anywhere whitespace-normal">
							<a
								href={fileUseHref(use)}
								target="_blank"
								rel="noopener"
								class="font-medium underline underline-offset-4"
							>
								{use.label}
							</a>
						</Table.Cell>
						<Table.Cell class="whitespace-normal">{fileUseLabel(use.kind)}</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	</div>
{:else}
	<p class="text-sm text-muted-foreground">{m.file_library_no_use()}</p>
{/if}
