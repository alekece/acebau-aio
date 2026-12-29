import { resolve } from '$app/paths';

import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';

type Item = components['schemas']['Item'];
type ItemKind = components['schemas']['ItemKind'];

/** Another item of the deleted item's kind, which the items referring to the deleted one can move to. */
export type Replacement = { id: number; label: string };

type DeletionImpact = components['schemas']['DeletionImpact'];

/** A required successor to pick whenever options remain, such as the next current version. */
export type Successor = {
	label: string;
	/** The option preselected when the picker opens or its previous choice disappears. */
	default: (options: readonly Replacement[]) => Replacement | undefined;
};

/** A deletion to confirm: what it is called, what it touches, what can replace the item, and the deletion itself. */
export type Deletion = {
	title: string;
	impact: () => Promise<DeletionImpact[]>;
	/** Absent when the item's kind offers no replacement. */
	replacements?: () => Promise<Replacement[]>;
	/**
	 * When set, one of the remaining replacements must be chosen whenever any exist, even without replaceable impact
	 * rows.
	 */
	successor?: Successor;
	/** Adds a replacement named `name`; absent when the kind offers no new replacement. */
	create?: (name: string) => Promise<Replacement>;
	action: (replacementId: number | undefined) => Promise<unknown>;
};

/** The identifier of the item's parent of `kind`. */
function parent(item: Item, kind: ItemKind) {
	return String(item.parents.find((owner) => owner.kind === kind)?.id);
}

function componentPage(kind: 'pieces' | 'materials' | 'filaments', id: string) {
	return resolve('/components/[kind]/[index]', { kind, index: id });
}

function pieceVersionPage(piece: string, version: string) {
	return `${componentPage('pieces', piece)}?version=${version}`;
}

function versionPage(product: string, version: string) {
	return `${resolve('/products/[id]', { id: product })}?version=${version}`;
}

function variantPage(product: string, version: string, variant: string) {
	return resolve('/products/[id]/versions/[version]/variants/[variant]', {
		id: product,
		version,
		variant
	});
}

const kinds: Record<ItemKind, { label: () => string; page: (item: Item) => string }> = {
	filament: {
		label: m.item_kind_filament,
		page: (item) => componentPage('filaments', String(item.id))
	},
	invoice: {
		label: m.item_kind_invoice,
		page: (item) => resolve('/invoices/[id]', { id: String(item.id) })
	},
	machine: {
		label: m.item_kind_machine,
		page: (item) =>
			resolve('/machines/[kind]/[index]', { kind: 'machines', index: String(item.id) })
	},
	material: {
		label: m.item_kind_material,
		page: (item) => componentPage('materials', String(item.id))
	},
	offer: {
		label: m.item_kind_offer,
		page: (item) =>
			item.parents[0]?.kind === 'filament'
				? componentPage('filaments', parent(item, 'filament'))
				: componentPage('materials', parent(item, 'material'))
	},
	print_profile: {
		label: m.item_kind_print_profile,
		page: (item) =>
			pieceVersionPage(parent(item, 'printed_piece'), parent(item, 'printed_piece_version'))
	},
	printed_piece: {
		label: m.item_kind_printed_piece,
		page: (item) => componentPage('pieces', String(item.id))
	},
	printed_piece_version: {
		label: m.item_kind_printed_piece_version,
		page: (item) => pieceVersionPage(parent(item, 'printed_piece'), String(item.id))
	},
	product: {
		label: m.item_kind_product,
		page: (item) => resolve('/products/[id]', { id: String(item.id) })
	},
	product_variant: {
		label: m.item_kind_product_variant,
		page: (item) =>
			variantPage(parent(item, 'product'), parent(item, 'product_version'), String(item.id))
	},
	product_version: {
		label: m.item_kind_product_version,
		page: (item) => versionPage(parent(item, 'product'), String(item.id))
	},
	product_version_file: {
		label: m.item_kind_product_version_file,
		page: (item) => versionPage(parent(item, 'product'), parent(item, 'product_version'))
	},
	product_version_option: {
		label: m.item_kind_product_version_option,
		page: (item) => versionPage(parent(item, 'product'), parent(item, 'product_version'))
	},
	purchase: {
		label: m.item_kind_purchase,
		page: (item) => resolve('/accounting/purchases/[id]', { id: String(item.id) })
	},
	receipt: {
		label: m.item_kind_receipt,
		page: (item) => resolve('/accounting/receipts/[id]', { id: String(item.id) })
	},
	recipe_line: {
		label: m.item_kind_recipe_line,
		page: (item) =>
			variantPage(
				parent(item, 'product'),
				parent(item, 'product_version'),
				parent(item, 'product_variant')
			)
	},
	referential: {
		label: m.item_kind_referential,
		page: () => resolve('/settings')
	},
	referential_entry: {
		label: m.item_kind_referential_entry,
		page: () => resolve('/settings')
	}
};

/** What an item of `kind` is, to a person. */
export function kindLabel(kind: ItemKind) {
	return kinds[kind].label();
}

/** The address of the page that shows the item. */
export function itemPage(item: Item) {
	return kinds[item.kind].page(item);
}
