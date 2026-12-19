import { paraglideVitePlugin } from '@inlang/paraglide-js';
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { execFileSync } from 'node:child_process';
import { defineConfig } from 'vite';

/** The build's version: the one given to the build, else the latest release tag or commit, else `dev`. */
function version() {
	if (process.env.ACEBAU_VERSION) return process.env.ACEBAU_VERSION;

	try {
		return execFileSync('git', ['describe', '--tags', '--match', 'v*', '--always', '--dirty'], {
			encoding: 'utf8'
		}).trim();
	} catch {
		return 'dev';
	}
}

export default defineConfig({
	define: {
		__APP_VERSION__: JSON.stringify(version())
	},
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Force runes mode for the project, except for libraries. Can be removed in svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// A single-page app: Caddy serves `index.html` for every page and the client router takes over.
			adapter: adapter({ fallback: 'index.html' }),
			// In development, Alt+X then a click on any element opens its source in the editor set by LAUNCH_EDITOR.
			inspector: {
				toggleKeyCombo: 'alt-x',
				showToggleButton: 'always',
				toggleButtonPos: 'bottom-right'
			}
		}),

		paraglideVitePlugin({
			project: './project.inlang',
			outdir: './src/lib/paraglide',
			emitTsDeclarations: true,
			// French unless another language was chosen in the app; a single-page app keeps it in the browser.
			strategy: ['localStorage', 'baseLocale'],
			// Must match the `paraglide` script, which writes to the same directory.
			outputStructure: 'message-modules'
		})
	],
	server: {
		proxy: {
			'/api': process.env.API_URL ?? 'http://127.0.0.1:8080'
		}
	}
});
