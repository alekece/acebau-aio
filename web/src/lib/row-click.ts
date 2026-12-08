/**
 * Whether a click on a table row is meant for the row itself, rather than for a control inside it such as an
 * action or a link; those handle their own clicks, so the row must not open too.
 */
export function isRowClick(event: MouseEvent) {
	return !(
		event.target instanceof Element && event.target.closest('a, button, input, [role="combobox"]')
	);
}
