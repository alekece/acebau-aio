<script lang="ts">
	import { api } from '#lib/api/client.js';

	const health = api.GET('/api/health');
</script>

<svelte:head>
	<title>Acebau</title>
</svelte:head>

<main>
	<h1>Acebau</h1>

	{#await health}
		<p>Vérification de l'API…</p>
	{:then { error, response }}
		{#if response.status === 204}
			<p>L'API est disponible.</p>
		{:else if error?.code === 'unavailable'}
			<p>L'API répond, mais n'est pas disponible pour le moment.</p>
		{:else}
			<p>L'API ne répond pas.</p>
		{/if}
	{:catch}
		<p>L'API ne répond pas.</p>
	{/await}
</main>
