/** A row of fields edited in place: it greys on hover, but its fields keep the page background. */
export const editableRow =
	'[&_[data-slot=input]]:bg-background [&_[data-slot=input-group]]:bg-background [&_[data-slot=select-trigger]]:bg-background [&_[data-slot=toggle-group]]:bg-background';

/** Marks a required field of a row being added with an asterisk on its top right corner. */
export function requiredCell(pending: boolean) {
	return pending
		? "relative after:pointer-events-none after:absolute after:top-2 after:right-1 after:leading-none after:text-primary after:content-['*']"
		: '';
}
