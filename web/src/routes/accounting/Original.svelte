<script lang="ts">
	import ZoomInIcon from '@lucide/svelte/icons/zoom-in';
	import ZoomOutIcon from '@lucide/svelte/icons/zoom-out';
	import PrinterIcon from '@lucide/svelte/icons/printer';
	import { Button } from '#lib/components/ui/button/index.js';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { getFile, fileContent } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let { id, title, controls = false }: { id: number; title: string; controls?: boolean } = $props();
	let src = $state('');
	let error = $state('');
	let pdf = $state(false);
	let frame = $state<HTMLIFrameElement>();
	let zoom = $state(100);

	$effect(() => {
		const controller = new AbortController();
		const file_id = id;
		let url = '';
		async function load() {
			const file = await getFile(file_id);
			pdf = file.extension === 'pdf';
			if (!pdf) {
				src = fileContent(file_id);
				return;
			}
			const blob = await ApiError.unwrap(
				api.GET('/api/files/{file_id}/content', {
					params: { path: { file_id } },
					parseAs: 'blob',
					signal: controller.signal
				})
			);
			if (controller.signal.aborted) return;
			url = URL.createObjectURL(new Blob([blob], { type: 'application/pdf' }));
			src = url + '#view=Fit&toolbar=0';
		}
		load().catch((e) => (error = ApiError.message(e)));
		return () => {
			controller.abort();
			if (url) URL.revokeObjectURL(url);
		};
	});
</script>

{#if error}<p role="alert">{error}</p>
{:else if !src}<p>{m.action_pending()}</p>
{:else}
	{#if controls}
		<div class="flex flex-wrap gap-2 print:hidden">
			<Button
				size="icon-sm"
				variant="outline"
				aria-label={m.invoice_zoom_out()}
				disabled={zoom === 100}
				onclick={() => (zoom -= 25)}
			>
				<ZoomOutIcon />
			</Button>
			<Button size="sm" variant="outline" onclick={() => (zoom = 100)}>{m.invoice_fit()}</Button>
			<Button
				size="icon-sm"
				variant="outline"
				aria-label={m.invoice_zoom_in()}
				disabled={zoom === 300}
				onclick={() => (zoom += 25)}
			>
				<ZoomInIcon />
			</Button>
			<Button class="ml-auto" size="sm" variant="outline" href={fileContent(id)} download="">
				{m.download()}
			</Button>
			<Button
				size="sm"
				variant="outline"
				onclick={() => (pdf ? frame?.contentWindow?.print() : window.print())}
			>
				<PrinterIcon />{m.invoice_print()}
			</Button>
		</div>
	{/if}
	<div
		class={[
			'w-full overflow-auto rounded-lg bg-muted print:overflow-visible',
			controls && 'h-[68vh] print:h-auto'
		]}
	>
		<div
			style:width={zoom + '%'}
			style:height={controls ? (68 * zoom) / 100 + 'vh' : undefined}
			class="print:h-auto! print:w-full!"
		>
			{#if pdf}<iframe bind:this={frame} {title} {src} class="h-full min-h-[68vh] w-full"></iframe>
			{:else}<img
					alt={title}
					{src}
					class={['w-full object-contain print:max-h-[95vh]', controls ? 'h-full' : 'max-h-[68vh]']}
					onerror={() => (error = m.error_not_found())}
				/>
			{/if}
		</div>
	</div>
{/if}
