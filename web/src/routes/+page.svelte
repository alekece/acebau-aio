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
	{:then { data }}
		{#if data?.status === 'ok'}
			<p>L'API et la base de données répondent.</p>
		{:else}
			<p>L'API répond, mais pas la base de données.</p>
		{/if}
	{:catch}
		<p>L'API ne répond pas.</p>
	{/await}
</main>
