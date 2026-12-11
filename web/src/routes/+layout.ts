import { loadDisplay } from '#lib/display.svelte.js';

// The app runs entirely in the browser; the API is the only server.
export const ssr = false;

// Lists and fields open as the display settings say; when they cannot be read, they keep their defaults.
export async function load() {
	await loadDisplay().catch(() => {});
}
