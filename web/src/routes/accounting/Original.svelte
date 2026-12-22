<script lang="ts">
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { getFile, fileContent } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let { id, title }: { id: number; title: string } = $props();
	let src = $state('');
	let error = $state('');
	let pdf = $state(false);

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
{:else if pdf}<iframe {title} {src} class="h-[68vh] w-full rounded-lg"></iframe>
{:else}<img
		alt={title}
		{src}
		class="max-h-[68vh] w-full object-contain"
		onerror={() => (error = m.error_not_found())}
	/>{/if}
