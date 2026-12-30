/** A fictional text PDF with positioned cells and a WinAnsi font. */
export function textPdf(name: string, creator: string, rows: string) {
	const offset = creator === 'Print';
	let content = offset ? '' : '1 0 0 -1 0 842 cm\n';
	for (const [i, row] of rows.split('\n').entries()) {
		for (const cell of row.split('|')) {
			const space = cell.indexOf(' ');
			const x = cell.slice(0, space);
			const text = Buffer.from(cell.slice(space + 1).replaceAll('€', '\x80'), 'latin1').toString(
				'hex'
			);
			content +=
				'BT /F1 9 Tf ' +
				(offset
					? x + ' ' + (800 - i * 20) + ' Td [<' + text + '>] TJ'
					: '1 0 0 -1 ' + x + ' ' + (40 + i * 30) + ' Tm <' + text + '> Tj') +
				' ET\n';
		}
	}
	const objects = [
		'<< /Type /Catalog /Pages 2 0 R >>',
		'<< /Type /Pages /Count 1 /Kids [5 0 R] >>',
		'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
		'<< /Creator (' + creator + ') >>',
		'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 842] /Resources << /Font << /F1 3 0 R >> >> /Contents 6 0 R >>',
		'<< /Length ' + content.length + ' >>\nstream\n' + content + 'endstream'
	];
	let pdf = '%PDF-1.7\n';
	let xref = 'xref\n0 7\n0000000000 65535 f \n';
	for (const [i, object] of objects.entries()) {
		xref += String(pdf.length).padStart(10, '0') + ' 00000 n \n';
		pdf += i + 1 + ' 0 obj\n' + object + '\nendobj\n';
	}
	pdf +=
		xref + 'trailer\n<< /Size 7 /Root 1 0 R /Info 4 0 R >>\nstartxref\n' + pdf.length + '\n%%EOF\n';
	return { name, mimeType: 'application/pdf', buffer: Buffer.from(pdf) };
}
export const indy = textPdf(
	'indy.pdf',
	'indy.fr',
	`140 Atelier Mauve|505 Boutique Étoile
60 Facture F-202005-42
60 Émise le 07/05/2020
60 Libellé|320 Quantité|420 Prix unitaire HT|560 TVA|675 Total HT
60 Lampe Galet|390 3|460 12,3456 €|555 20,00 %|675 37,04 €
60 Échéance de paiement|450 Total HT|675 37,04 €
60 31/05/2020|450 Remise globale|675 -2,04 €
450 Total HT final|675 35,00 €
450 TVA|675 7,00 €
450 Total TTC|675 42,00 €`
);
export const shopify = textPdf(
	'shopify.pdf',
	'Chrome',
	`250 Date d'émission
250 4 février 2032
250 Numéro de facture|610 Total de la facture
40 FACTURE
250 INV-FR-902|690 27,60 €
250 Date de fourniture
250 6 février 2032
40 Facturer à|250 Expédier à
40 Boutique Azur|250 Dépôt
40 8 rue du Lys
40 Description|360 Quantité|460 Prix unitaire|560 Taux de TVA|710 Montant
40 Vase|405 2|490 8,00 €|610 20 %|720 16,00 €
710 -1,00 €
40 Tasse|405 1|490 5,00 €|610 20 %|720 5,00 €
440 Sous-total|720 20,00 €
440 TVA|475 (20 %)|720 4,00 €
440 Expédition|720 3,00 €
440 Expédition TVA|540 (20 %)|720 0,60 €
440 Total|720 27,61 €`
);
export const ankorstore = textPdf(
	'ankorstore.pdf',
	'Print',
	`400 Commande n°54 du 03/02/2032
400 N° de facture : FR2032XY-901
400 Date de facture : 04/02/2032
400 Date d'échéance : 04/03/2032
40 Facture émise au nom et pour le compte de :|400 Adresse de facturation :
40 Atelier Mauve|400 Boutique Azur
40 3 rue Bleue|400 8 rue du Lys
40 Description|340 Prix unitaire HT|440 Quantité|520 Total HT
40 Vase
40 Origine: France
40 SKU: VAS|360 8,00 €|480 2|530 16,00 €
40 TVA: 20%
40 HS Code: -
40 Tasse
40 Origine: France
40 SKU: TAS|360 4,00 €|480 1|530 4,00 €
40 TVA: 20%
40 HS Code: -
370 Montant total HT|530 20,00 €
370 Montant total TVA|530 4,00 €
370 Frais de livraison (HT)|530 3,00 €
370 TVA sur les frais de livraison|530 0,60 €
370 Montant total TTC|530 27,60 €
40 Facture éditée par Ankorstore, SAS`
);
