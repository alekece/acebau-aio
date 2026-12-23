/**
 * Whether a click is meant for the table row. Controls and targets marked `data-row-click-ignore` leave the row
 * inactive.
 */
export function isRowClick(event: MouseEvent) {
	return !(
		event.target instanceof Element &&
		event.target.closest('a, button, input, [role="combobox"], [data-row-click-ignore]')
	);
}
