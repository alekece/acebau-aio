// Example settings to validate the style; the real screen reads and saves them through the API, which applies them.
import { DEFAULT_SKU_PATTERN } from './settings.js';

export const settings = $state({
	/** How every SKU is made: each part in braces becomes its code, and the text around it stays. */
	skuPattern: DEFAULT_SKU_PATTERN
});
