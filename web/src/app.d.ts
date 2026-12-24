// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
	/** The version the app was built from. */
	const __APP_VERSION__: string;

	namespace App {
		// interface Error {}
		// interface Locals {}
		// interface PageData {}
		interface PageState {
			bankDebit?: number;
			declarationReceipt?: { id: number; filed: boolean };
			ca3Source?: string;
		}
		// interface Platform {}
	}
}

export {};
