# Specification

Acebau is a design brand that makes 3D-printed objects. This application is its back office. It has one user, the
brand's owner, who will also let AI assistants work with it through an MCP server.

The application is built one screen at a time. Each screen gets its own section below once the maintainer has
agreed its design; until then, this document only records the product's direction and the rules already decided.

## Principles

- **Real costs.** Every cost is calculated from current prices and exact quantities, so margins can be trusted.
  Production costs exclude VAT: the brand recovers VAT on what it buys to produce.
- **Prices change.** Suppliers' prices move with promotions. Each priced item keeps its current price, used by
  every calculation, and a dated history of every price it has had, starting with its first. A value derived from
  prices, such as a material's best offer, is calculated when needed and has no history of its own.
- **Exact numbers.** Quantities and money are stored exactly with their unit. A division that does not end, such as
  10 € for 3, is carried to ten decimal places; apart from that, values are rounded only for display.
- **The server decides.** Calculations and rules run in the API, so the web app and AI assistants always agree.

## Screens

The first release is made of these screens, planned in this order, each one building on the previous ones:

1. **Machines and environments.** Printer models, the physical machines bought, and the environments they run in.
2. **Components.** The printed pieces, materials and filaments a product is made of, and the suppliers selling them.
3. **Products.** Products, their versions, options, variants and recipes, and the calculated cost, prices and margins.
4. **Settings.** What every screen shares: the vocabularies and attributes with their codes, the SKU pattern, the cost
   shown and the target margins, the theme, language, page sizes and preferred units.
5. **[Stock](#stock-screen).** What each workshop holds, what is available, what changed and what to buy.
6. **Finance.** The receipts and expenses books, issued invoices, bank reconciliation and monthly returns.

Atelier and Finance share one [file library](#file-library-screen).

## Interface

Every screen follows the same rules, so what is learnt on one works on the others.

- **Pages.** Every page takes the whole width of the screen; on a large screen, fields and table columns use the
  room rather than leaving it empty. The header shows a breadcrumb and, on a page with tabs, the open tab, which
  is also kept in the address.
- **Lists.** A screen lists its items in a table, with tabs when it has several kinds of item. A table has a search
  field, sorts by a click on a column header, and shows 15 rows a page by default; a table inside a page shows 10.
  Clicking a row, or its name from the keyboard, opens the item's own page, with a breadcrumb back to the list.
- **Row actions.** Duplicating and deleting show as icons at the end of each row on a wide screen and gather in a
  menu on a small one. Every button showing only an icon shows its label on hover; a chevron folding rows away does
  not need one.
- **Creating.** A button at the top right of a list or section opens a dialog asking for the essential fields,
  then the new item's page opens to fill in the rest.
- **Deleting.** A deletion, from a list or from a table inside a page, asks for confirmation first and is permanent.
  What is part of the item, such as a version's variants or a material's offers, is deleted with it. What needs it, such
  as a machine its environment, is deleted too, and what only uses it, such as a material its category, loses the value.
  One exception: products are never deleted with the collection or category they are classified by, which is deleted
  only once a replacement takes it in those products. Records, such as sales, invoices or stock movements, keep their
  own copy of the name, SKU, price and quantities and lose only the link; an issued one is never deleted but cancelled
  by another, such as a credit note. The confirmation lists what is deleted and what loses a value, grouped by kind, a
  deleted row struck through and unfolding what it takes, a hint saying the other rows lose the value; each row opens
  its item's page in a new tab, and the list is read again when the window regains focus. When items refer to the
  deleted one, « Remplacer par… » names another item of its kind: they move to it, then the item is deleted with its
  parts; where a replacement is required, the deletion waits for one. A replacement its rules refuse, such as a
  material of another unit or one making two products alike, changes nothing, and the confirmation shows the
  conflicting items in red with the reason.
- **Item pages.** The title shows the saved name, and the version when the item has versions, with a new version
  as the page's main action. Calculated figures sit in blocks under it, a detail such as a cost's split showing on
  hover. The rest is made of sections: a title, its actions on the right, then its content in a frame, fields or a
  table. On a large screen, sections are cards side by side, the main information on the left, in two thirds of
  the width, and what supports it on the right, such as the 3D model and the files; cards of a line take the same
  height, and they stack on a small screen. A wide table, such as the variants, takes the whole width. Only a long
  section, such as the variants or a recipe, folds away from the chevron before its title. A description or a note
  stays in the card of the fields it describes. An empty table shows an icon and a short label.
- **Saving.** A field saves when it is left or, for a choice, when it is picked; there is no save button. An icon
  in the header, after the breadcrumb, shows the save in progress, then done, or failed. A success shows nothing
  more; an error always says why.
- **Tables edited in place.** In a page, the rows of a table, such as a piece's profiles or a material's offers,
  are edited where they are. The table's last row adds one: it turns into the new row, whose first field takes the
  focus, and comes back under it. A new row stays apart, with its required fields marked, until it is confirmed or
  cancelled; removing a row asks first.
- **Files.** Adding or changing a file on an Atelier item opens the library picker, which also imports a new file. A 3D
  model shows as a card with the picture saved in its file. Clicking its picture opens the model in 3D, to rotate,
  zoom and pan. The card's actions download it or detach it. A block of files has its action at the right of its
  title: « Ajouter un fichier », or « Remplacer » once its single file is set.
- **Colours.** A colour shows as a dot of its shade before its name: filaments, colour attribute values, and
  machine states (available, in maintenance, broken).
- **Costs.** A manufacturing cost shows one value: at best quality by default, or at best price, as set in the
  settings. Its split shows as a chart.
- **Margins.** A margin is coloured against its target.
- **Pictures.** A product shows the picture of its 3D model next to its name.
- **Hints.** A hint is one plain sentence a user understands at a glance.

## Cost model

Each screen's design refines these rules.

### Machines and environments

- A **machine model** is described once: brand, name, average power, lifetime in printing hours and yearly
  maintenance.
- A **machine** is one physical printer of a model, with its own purchase price, since the same model can be
  bought at different prices, and the additional parts it needed to start, such as a build plate or nozzles. Its
  nozzle diameter matters because some pieces can only be printed with a given nozzle. It counts the hours it has
  printed, read from the printer until production records them.
- An **environment** is a place machines run in, such as the home workshop or a future factory. It sets the
  electricity price, the utilization rate (the share of time its machines are expected to print), its fixed
  costs such as rent, and the labour rate of the people who work there.
- A machine's expected printing hours per year are the hours in a year times its environment's utilization rate.
- A machine's hourly cost adds up:
  - its electricity: its model's average power at the environment's electricity price;
  - its amortization: its purchase price and additional parts over its model's lifetime in printing hours, plus its
    model's yearly maintenance over its expected printing hours per year;
  - both increased by the overhead rate for unexpected expenses;
  - its share of the environment's fixed costs: the yearly fixed costs spread over the expected printing hours of
    the environment's machines.

### Products

- A **printed piece** takes a mass of filament and a printing time, both depending on the machine that prints it.
  Its cost is the filament's mass, increased by the loss rate for failed prints and purges, times its price per
  kilogram, plus the printing time times the machine's hourly cost. Each piece is costed on its own, on every
  available machine of the environment its product version is made in with a profile for its model and nozzle, so
  the pieces of a variant may print on different machines. A piece that no machine there can print has no cost.
- Each printed piece of a recipe is printed in the filament chosen for it on that line.
- A material or a filament is priced at its best offer: the lowest unit price, or the lowest price per kilogram,
  among the places selling it.
- The **manufacturing cost** of a variant is its whole cost: its printed pieces (filament and machine time
  included), its materials, its packaging and its labour. It has two values: at **best price**, each piece on the
  profile and machine that print it for least, and at **best quality**, each piece on its best rated profile, then
  for least. When a line of its recipe has no cost, such as a material without an offer or a piece no machine of its
  environment can print, the line tells why and the variant's cost adds up its other lines and its labour: it is a
  minimum, and its margins are maximums, which warn only when under their target. A figure over several variants
  counts such a variant at its minimum cost and maximum margins, and says it does.
- The **labour** is one all-in time required on the product version, from starting the machines to packing, at the
  labour rate of the environment the version is made in.
- The **shipping cost** is the carrier's price and the sales channel's fees.
- Only a variant holds a selling price, stored excluding VAT (HT). The reseller price is the public HT price
  divided by the version's reseller divider, 2.2 by default.
- A variant's **margin** is its HT price less the manufacturing cost selected in settings, divided by that price.
  Direct sales use the public HT price and reseller sales use the reseller HT price. A zero price has no margin.
- The **suggested price** is the higher public HT price needed to meet the direct and reseller margin targets,
  rounded up to the nearest cent. It uses the complete manufacturing cost selected in settings and the version's
  reseller divider. If a cost is missing or a target cannot be met, the suggestion is unavailable and gives the reason.
- The loss rate and the overhead rate are global settings.

## Fleet screen

One page, **Fleet**, with three tabs: Machines, Models and Environments, each listing its items as the interface
describes.

### Machines

- Columns: nickname, model, nozzle, environment, state, hourly cost and lifetime used. The hourly cost matches
  the machine’s page and includes its unit.
- A machine is available, in maintenance or broken. A new machine is available. Its state changes where it shows,
  in a list, on its page or in the table of a model or an environment, without opening it. Only an available
  machine can be used for production, but every machine shares its environment's fixed costs.
- Creating asks for the nickname, model, environment, nozzle, purchase price and printed hours.
- Its page shows its state, its hourly cost and the lifetime used, then its fields: nickname, model,
  environment, purchase price, additional parts, purchase date, nozzle diameter and printed hours.
- The lifetime used is the machine's printed hours over its model's lifetime, as a percentage that can pass 100 %.
  It turns to a warning at the configured threshold, 80 % by default, and to an alert from 100 %. The list shows
  only the percentage, changing its text colour for warnings and alerts. On hover or keyboard focus it gives
  printed hours, the model’s rated hours, and the hours remaining or the overrun.

### Models

- Columns: brand, name, average power, lifetime and number of machines.
- Fields: brand, name, average power (W or kW), lifetime in printing hours and yearly maintenance.
- Its page lists its machines: nickname, environment, nozzle and state.

### Environments

- Columns: name, electricity price, utilization rate, fixed costs, labour rate and number of machines.
- Fields: name, electricity price per kWh, utilization rate, labour rate per hour and fixed costs (per month or per
  year). Fixed costs default to zero.
- Its page lists its machines: nickname, model, nozzle and state.
- Deleting an environment without a replacement deletes the product versions made there; while one of them is the
  current version of a product with versions made elsewhere, the deletion is refused until another version is made
  current.

### Acceptance

- Prices are entered and shown excluding VAT unless stated otherwise.
- A quantity can be entered in any unit its field offers and is kept exactly; switching the unit only changes how
  it is shown.
- Changing a price or a rate updates the hourly cost of every machine it affects.
- A confirmation listing many machines scrolls within the dialog.

## Components screen

One page, **Components**, with four tabs: Printed pieces, Materials, Filaments and Suppliers, each listing its items
as the interface describes.

### Printed pieces

- A printed piece is known by a unique reference made of the product, the piece and the size, such as
  `ORBIT-SOCLE-L`, written in the monospaced font of references and SKUs. Each size is its own piece, with its own
  versions; searching `ORBIT-SOCLE` finds every size.
- Columns: reference, current version, number of profiles, and the printing time and filament of its best
  profile: the best rated one, then the fastest.
- A piece without any profile shows a warning among its row's actions; clicking it adds a profile in a dialog.
- Creating asks for the reference and an optional description, and makes the piece with its version 1, which is
  current. Its 3MF file is added on its page.
- A piece keeps every **version** of its model, so an old piece can be reprinted, for instance to repair a customer's
  lamp. Each version has its own description, for notes such as printing it upside down, its own 3MF file when it
  has one, and its own profiles. The piece's page shows the current version first: choosing another version makes it
  current at once. A version's file can be viewed in 3D or downloaded. To correct a small printing defect, link a
  different 3MF file to the version. A real change is a new version.
- **New version** adds the version numbered after the last number the piece gave and makes it current. Its
  dialog offers « Reprendre la description et le fichier 3MF » and « Copier les profils » of the version shown,
  both checked and independent; with neither, it starts blank. A copy links the same 3MF file.
- Each version has **print profiles**, one per machine model and nozzle diameter: the printing time, the filament
  mass of one piece, the most pieces that fit on a plate and a quality rating from one to five stars. A full plate
  takes the time and filament of one piece times the pieces on it. A machine can print the piece only with a
  profile for its model and nozzle; among available machines, the best rated profile wins. The profiles are a table
  edited in place.
- A piece always has a version: deleting its last one deletes the piece. Deleting the current version asks for the
  version that becomes current in its place, which also takes the recipe lines using the deleted one.
- A version number is never given again nor shifted: once v3 is deleted, the next version is still v4. The version
  picker lists every number up to the last one given, the deleted ones greyed out and not selectable.

### Materials

- A material is a supply that goes into a product, such as an E14 socket or a shipping box. Fields: name, category,
  unit, kind and an optional one-line note, such as a compatibility. The unit says how a product uses it: by the
  piece, the metre or the gram. Categories form a vocabulary that grows by typing a new term. The kind, picked from a
  select, says what it is used for: a component by default, or packaging.
- Columns: name, category, best price per unit and number of offers.
- An **offer** says where to buy it: supplier, brand, lot price excluding VAT, quantity per lot in the material's
  unit, such as a 10 m roll, and link, opened from its row when there is one. The unit price is the lot price over
  the quantity per lot; the offer keeps both, so a cost multiplies by the quantity before dividing and stays exact.
  The best offer is found by comparing lot prices cross-multiplied by the other offer's quantity per lot; it is
  never stored, and each offer's price history records its lot price and quantity per lot. The offers are a table
  edited in place.
- The same material from two brands is one material with two offers when they are interchangeable, and two
  materials when they are not.

### Filaments

- A filament is one colour of a brand's range, such as Extrudo PLA Matte Café, since colours of the same range can
  cost differently. Fields: brand, kind, colour and an optional one-line note. The colour is a value of a colour
  attribute, picked or added there by typing, so its shade is that value's. The brand is picked from those already
  used or typed anew. Kinds form a vocabulary,
  seeded with the common ones (PLA, PLA Matte, PLA Silk, PETG, ABS, ASA, TPU, …), that grows by typing a new term.
- Columns: brand, kind, colour, best price per kilogram and number of offers.
- An offer gives the supplier, the price per kilogram excluding VAT, the number of 1 kg spools per lot and the link.
  A lot can hold one or more spools. Changing the lot size preserves price history and the price per kilogram
  used for costs and margins.

### Suppliers

- Fields: name, website, email, phone and note. The email and phone are checked once the field is left; the phone
  is grouped as it is typed and read as French without a country prefix.
- An offer can create a supplier by typing a new name.
- Its page lists the offers it makes, materials and filaments together: the item, its brand and its price.
  Clicking one opens the item; offers are edited there.

### Acceptance

- A piece's file is the 3MF model exported from the modelling software and keeps its name; a new version never
  replaces an older one's file.
- Sorting, searching and pagination work on every list and every table inside a page.

## Products screen

One page, **Products**, listing the products as the interface describes; a product opens its page, and a variant
its own page under it.

### Products and versions

- A product is named by its **category**, such as Lampe, its **collection**, such as Orbit, and an optional name
  of its own to tell apart products of the same category and collection, such as Mono: « Lampe Orbit Mono ».
  Categories and collections form vocabularies that grow by typing a new term. Category, collection and name are
  unique together: a category and a collection hold one product without a name.
- A product has **versions**. A version holds the reseller divider, the labour time of its variants and the
  environment they are made in, the description, the files, the assembled 3D model, the options and the variants.
  The product shows its current version, whose variants are listed and costed. Choosing another version makes
  it current at once. **New version** adds the version numbered after the last number the product gave and
  makes it current. It keeps the labour time and environment. « Reprendre la description et les fichiers »
  and « Reprendre les options et variantes », both checked, start it from those of the current version.
  Copied variants keep their own exact HT price or remain unpriced.
  A copy links the same model and attachment files. A product's first version is made in the only environment
  when there is just one.
- A product always has a version: deleting its last one deletes the product, and deleting the current version asks
  for the version that becomes current in its place. A version's archived variants go with it like the others. Past
  sales never block a deletion: a sale keeps its own copy of the name, SKU and price.
- Version numbers follow the printed pieces' rule: never given again nor shifted, and the deleted ones greyed out in
  the version picker.
- Creating asks for the category, collection, name, reseller divider (2.2 by default),
  labour time and description, and for the environment when there is more than one. The only one shows without a
  choice. A copy starts from the labour time and environment of its source's current version.
- Its page shows the current version's reseller divider, labour time, environment and labour cost in
  **Prix et fabrication**. The environment shows without a choice when there is only one, and the labour cost is
  the labour time at the environment's labour rate.
- Product and version summaries count active variants and show ranges for their public prices HT and TTC, reseller
  HT price (on hover), manufacturing cost and both margins. Each range uses only the active variants with that
  figure. The summary indicates when active variants are unpriced. Without active priced variants, it shows
  no prices or margins. The web app derives the public TTC range from the endpoints of the HT range for display
  only. The version's attachments each link a library file.
- The list shows the name, version, collection, category, number of variants and price; on a wide screen, both
  margins too.
  When the variants differ, a figure shows the lowest with « ≥ ». A product unfolds to show its variants.

### Options

- Options come from **attributes**, defined once for every product: an attribute, such as Couleur, and its values,
  each with a short code for SKUs, such as Café `CA`. The settings manage the attributes; a product can add an
  attribute or a value on the way, with a code suggested from its name.
- A product takes an attribute as an option, under a name of its own, and picks the values it uses: a lamp in two
  colours has the options « Couleur du socle » and « Couleur de l'abat-jour », both from Couleur. Unpicking a value
  used by variants deletes them, confirmed as any deletion.
- An edition of a product, such as « Origine », is an option, not a part of the product's name: each variant of the
  edition has its own recipe.

### Variants

- A variant is one combination of the version's options, with a **SKU**, an optional photo, an optional public HT
  price, its own length, width, height and weight, all optional, and its recipe.
- The SKU follows one pattern for the whole application, `{collection}-{category}-{name}-{options}` by default and
  changed in the settings. Each part is replaced by a code and empty parts are left out with their separator;
  `{options}` puts the code of each option value, in the order of the options, with a dash between them:
  `ORB-LAM-M-CA`. A pattern without `{options}` numbers the variants of a product that would share a SKU.
- A collection, a category, a product's name and an option value get a code when they are created: the first three
  letters of their name in capitals, two letters of each word for an option value (Bleu ciel is `BLCI`), with a
  number when another one already has it. A renamed product keeps its code, so its SKUs stay the same. The settings
  list the collections, categories and attribute values to change their code, for instance to the English word. Two
  variants cannot share their options, so neither their SKU.
- A SKU is set when the variant is created and kept: the shop, labels and stock use it. When the options change, a
  button regenerates it, shown only when the new SKU is free.
- A variant can be archived instead of deleted. It keeps its SKU, price, characteristics and recipe and can be restored.
  The product page lists the archived variants last, greyed out, and each still opens its page.
- Creating or duplicating a variant asks for its options and shows the SKU they make. A new variant can start from
  another one's recipe. A duplicate prefills the source's price, if set, and can save a different price or leave
  it blank. A copy takes the source's recipe and characteristics unless unticked.
  A copied variant links the same photo as its source.
- **Prix public HT** is the only editable price on creation, duplication and editing. **Prix public TTC** is
  read-only alongside it, with two decimal places and no selector. Clearing the HT price leaves it unset.
  Zero is a price. Other edits keep the stored HT price. **Prix revendeur HT** is read-only. An unpriced variant
  shows its manufacturing cost when known. Its reseller price and margins are absent.
- The variant page shows its public HT price (the reseller price on hover), its manufacturing cost and both margins.
  Its photo shows next to its SKU. Clicking it opens the picker to link a different image.
- **Prix suggéré HT** gives the suggestion and explains on hover or keyboard focus which margin target sets it.
  When priced, the variant shows its current HT price minus the suggestion as a signed amount in small text below
  the suggestion. On creation or editing, including creation with a starting recipe, « Utiliser le prix conseillé »
  fills or replaces the public HT price when a suggestion is available.
  The suggestion updates independently of the selling price.
- The **recipe** is a table edited in place. A line picks an element in one list, grouped into printed pieces,
  materials and packaging (the materials of the packaging kind); a printed piece then asks for its
  filament and is used in one of its versions, its current one by default, so a new product version can move to a
  new version of a piece while the previous one keeps its own. The quantity is in the element's unit. A line shows
  its cost before confirmation, or « — » with the reason on hover when it has no cost. The table sorts by any column
  and otherwise keeps the order of the groups.

### Acceptance

- The API supplies costs, HT prices and margins. Only for display, the web app multiplies the public HT price
  by one plus the global VAT rate using decimal arithmetic and rounds the TTC result to two decimal places.
- When version defaults are retired, every existing variant keeps its exact effective HT price, including
  archived variants, and its reseller price and margins stay the same. Old defaults stay recoverable, including
  for versions without variants.
- An incomplete cost shows « ≥ » and its margins « ≤ », including in a range. One muted warning triangle says
  « Coût incomplet » beside the SKU on the variant page and in the product's variants table, or beside the product
  name in the Products list.
- Hints sit beside labels: the price gives the reseller price and each margin label gives its target
  whether the margin meets it or not. A negative margin uses the error colour; a nonnegative margin below target uses the warning colour.
  The values themselves have no icons or tooltips.
- A variant created from a version's options gets the SKU of the pattern; changing its options never changes its
  SKU by itself.

## File library screen

« Fichiers » opens **Bibliothèque de fichiers** from the main navigation, outside Atelier and directly above
« Paramètres ». A file's contents are fixed at import. Changing a file on an Atelier item links a different
library file. Detaching a file or deleting the item that uses it leaves the file in the library.

### Library

- The table shows each file's thumbnail, full name with its extension, type, date added, size and number of entities
  using the file. The thumbnail shows the image or model preview when available, otherwise an icon.
  The total size below the list includes each upload, even when two files have the same contents.
- Search matches the file name. The type filter uses the file's library type. « Non utilisés » shows files with zero uses.
  « Doublons » shows every file whose contents match another
  file, even if the names differ. The filters can be combined. The result count reflects the filters.
- Clicking a row opens the file's page, under the library in the breadcrumb. It shows the preview and the date
  added and size, and edits the name and the type in place. A paginated table lists each entity using it and what
  it uses it as, such as a product's 3D model.
- « Importer un fichier » opens the computer's file picker and adds the chosen file to the library. Its type is
  « Modèle 3D », « Image » or « Fichier », from its format here and from the field it is imported for in the
  picker, and can be changed on its page. Reimporting the same contents creates another library entry.
- A file without content shows a warning triangle with the tooltip « Contenu manquant ». Following it opens the
  file's page, whose preview is a grey placeholder.

### Picking a file

- A block's « Ajouter un fichier » or « Remplacer » opens the picker; there is no drop zone. Clicking a variant
  photo opens it too.
- The picker is a paginated table with checkboxes, thumbnails, names, types, dates and sizes. Search by name, the
  type filter and « Importer un fichier » sit above it, on the right. Clicking a row checks it and « Sélectionner »
  links what is checked: one file for a model or a photo, any number for a product's files. An imported file shows
  first in the table, checked. A picked file keeps its type.
- Pickers always exclude protected files and show only files with content compatible with the field. A printed
  piece version takes 3MF, an assembled product model takes 3MF, STEP, STP or STL, and a
  variant photo takes an image. Attachments accept any format.
- In the picker, only the table scrolls. The title, search, type filter, import and actions stay visible.

### Deleting files

- Delete one unprotected file at a time from its row. Confirmation names the file and lists each entity losing a
  link, with what it used the file as. Confirming removes the file and its links. All other data on the listed
  entities stays as it was. An unprotected file can still be deleted from the list when its content is missing,
  including after an interrupted deletion.
- For current and earlier financial documents, a lock replaces the delete action. Its tooltip explains that
  the file is kept with the record. The server refuses deletion of these files before touching stored content,
  even when content is missing.

### Acceptance

- Attach a 3MF file to a printed piece version and delete the piece. The file appears under « Non utilisés ». Link
  the file to another piece version, then import the same contents again. « Doublons » shows both uploads.
- Delete the original from the library. The confirmation lists the second piece's version. That version remains
  and its model block is empty. The other upload remains in the library.

## Settings screen

### Referentials

- Vocabularies and attributes are both **referentials**: lists whose entries, kept in the order they were added,
  each hold a name, unique in its list, and, as the list's shape says, a code for SKUs, unique in its list, and a
  shade.
- Two sections, **Vocabularies** and **Attributes**, each listing its referentials on the left with how many
  entries each holds, and showing the chosen one's terms or values on the right, in a table edited in place. Each
  shows how many items use it.
- The built-in vocabularies are collections, product categories, material categories, filament kinds, sales
  channels and payment methods. The terms of collections and product categories also have a
  code for SKUs. A vocabulary grows here or by typing a new term in its field.
- An attribute has a name, a type, text or colour, kept once created, and values, each with a code; a colour value
  also has its colour, picked with a colour picker. A new attribute is created in a dialog asking for its name and
  type.
- Renaming a term, an attribute or an attribute value renames it wherever it is used, products and variants
  included.
- Any of them can be deleted, in the confirmation every deletion opens. A term or an attribute value lists the variants
  deleted with their value, and the materials, filaments and options losing their category, kind or value.
  « Remplacer par… » offers the other entries of the same referential, or a new one typed in it, added when the
  deletion is confirmed. A collection or product category that products take lists them as requiring a replacement:
  « Remplacer par… » then offers no « Aucun remplacement », and the deletion waits until one is picked.
  An attribute lists its values and its options, each taking the variants taking one of its values, without a
  replacement.

### Products

- The **SKU pattern** is a text in which each part in braces, collection, category, name and options, becomes its
  code; the text around them stays, so a prefix or another separator can be set. A button per part inserts it
  where the cursor stands, another restores the default pattern, and the SKU it makes for a variant of the
  catalogue shows beside it.
- **Costs:** the cost shown, at best price or best quality, and the loss and overhead rates, in percent added.
- **Target margins:** the direct and reseller margins, in percent, under which a margin shows as a warning.
- **VAT:** one global rate for public selling prices, initially 20 %. Changing it updates TTC and keeps HT,
  reseller prices and margins fixed.

### Machines

- The share of a model's lifetime from which a machine shows as ageing. Maintenance settings will join it.

### Stock

- Each [defect severity](#finished-products-with-defects) has a discount from 0 to 100 % in whole percentages.
  « Léger », « Moyen » and « Important » start at 10 %, 20 % and 30 % respectively.

### Display

- The theme, light, dark or the system's, and the language, French or English, apply at once, without reloading.
- The rows per page of a list and of a table inside a page, and the opening period for accounting.
- The preferred unit of lengths, masses, powers and durations: the unit a field opens in, another one still being
  available in the field.

### Entreprise

- The trade name, business start date, VAT liability start date and one fiscal category per activity.
- The VAT liability start date is separate from the VAT rate for public selling prices. An unknown start date
  and a confirmed VAT exemption are distinct.

### Acceptance

- The browser keeps the theme, language and opening period. The API applies shared settings to the web app
  and the MCP server alike.
- Changing the SKU pattern or a code never changes an existing SKU.

## Stock screen

**Stock** opens on an overview of one environment. If there is only one, Stock uses it automatically. Otherwise
the owner chooses one before viewing balances or recording a movement. Stock and the Atelier catalogue share
that choice without saving a default. Stock movements create no production run, order or Finance entry.

### References and balances

The [four lists](screens/README.md#stock-v8) track these **references** separately.

| List | What counts separately | Unit |
| --- | --- | --- |
| Filaments | Each colour, grouped by brand and range | Grams |
| Composants | Each material, including packaging | The material's unit, by the piece, metre or gram |
| Pièces imprimées | Each pairing of a piece version and a filament used in a recipe or counted in stock | Whole pieces |
| Produits finis | Each finished variant, grouped by product | Whole units |

- Each reference has its own physical count and optional storage location in each environment. Its page lets the
  owner edit both and shows the reserved and available quantities, defects where applicable, trend and history.
  The server supplies exact balances, totals and movement previews to the web app and MCP.
- **En stock** includes everything physically present. **Disponible** deducts reservations and, for finished
  variants, units with defects. Those two quantities are protected and cannot overlap.
- Until the first count, the balance is unknown (—). A counted zero is known. A group with some counts missing
  shows how many are missing and marks its partial physical and available totals with ≥.
- In Atelier, **Disponible** shows availability for the same references and their groups. Any missing count
  leaves the group total unknown. The only stock action there is counting, offered for missing counts alone.
- The lists support search, filters, sorting, pagination and column choices. Returning to a list restores its
  tab, search, filters, order, page and expanded groups. Each list keeps its own column choices.

### Movements

A movement can cover several references, each listed once. The owner checks the quantities before and after each
change. All lines and their history are saved together. If any line fails, nothing changes. Quantities must
be positive except for counts. No balance can become negative.

- A **count** sets the physical balance, including zero. It cannot fall below the sum of protected quantities.
  The shortcut to reset a positive balance to zero asks for confirmation. It refuses if the balance has changed
  since the prompt or any stock is protected, and explains why.
- A **receipt** adds the quantity received. It can name a supplier or reference and record the actual cost of
  the lot on each line. These costs stay with the receipt, independent of offers, manufacturing costs and margins.
- A **withdrawal** takes available stock out of the workshop. A **reservation** sets available stock aside
  and a **release** frees up to the amount reserved. Both leave the physical balance unchanged.
- A **transfer** moves available stock between two different environments. It records both sides together.
  A receipt or transfer into uncounted stock requires an opening count there, recorded before the addition.
- The overview lists movements across references and each reference keeps its own history. Each entry gives the
  date, operation, optional note, physical change and new balance. It keeps the original name, SKU when present,
  unit and quantities through catalogue edits and deletion.

### Finished products with defects

- A defect sets aside one available unit of a finished variant. Each affected unit has one entry with a required
  description and severity, both editable. The owner can inspect defects by variant, product or environment.
- The discounted price follows the variant's current public HT price and the current discount for that severity.
  An unpriced variant has no discounted price. A price of zero remains zero.
- Removing the defect returns the unit to normal availability. Marking it sold takes it out of physical stock.
  Each action asks for confirmation. The history records the defect, edits and outcome.

### Overview and activity

- Four shortcuts open the filaments and materials to replenish, the references still to count and the finished
  units with defects. **Filaments sans sortie** lists colours in stock without a withdrawal in the chosen period,
  heaviest first. Opening a colour keeps that period.
- A reference's trend shows physical stock at the end of each day, leaving days before its first count unknown.
  The trend and the list of unused filaments each cover 7, 30, 90 or 365 days, initially 30.
- The trend summarises receipts and withdrawals over the period and gives the last withdrawal, or last sale for
  a finished variant. Sales count as withdrawals. Counts, transfers and changes in reservations do not measure
  consumption. For filaments and materials, days of cover equal availability divided by the period's average
  daily withdrawals. Without withdrawals, cover is unknown.

### Replenishment

- **À racheter** and the stock lists flag a counted filament colour when at most 1 kg remains available
  after reservations in the selected environment. This is the mass of one spool, even when sold in larger lots.
  Materials, including packaging, trigger an alert only at zero available. Uncounted references, printed pieces
  and finished variants never trigger purchase alerts.
- For a flagged supply, the server suggests how much to buy. It subtracts availability from the last 30 days'
  withdrawals and rounds a positive shortfall up to whole lots of the best offer. The breakdown gives the
  shortfall, lot size, suggested purchase and expected availability after receipt. A covered need requires no
  purchase. Without withdrawals there is no estimate. Without an offer, a shortfall has no suggested lot quantity.

### Acceptance

- Count 500 g of one colour, receive 1 kg and reserve 300 g. The workshop holds 1,500 g with 1,200 g available.
  A count of 200 g fails. Release the reservation and confirm a reset. Both Stock and Atelier show zero.
  The same colour in a second workshop still shows — until counted.
- With 1,100 g of a filament available, reserving 100 g triggers the alert. Releasing it clears the alert.
  One available shipping box raises no alert. Reserving that last box does.
- With 3,690 g withdrawn in 30 days and 460 g available, the shortfall is 3,230 g. One lot of five 1 kg spools
  brings availability to 5,460 g on receipt.
- Of four finished units, mark one defective. Three remain available. A 20 % discount gives 96 € on a price of
  120 € HT, then 80 € when the price changes to 100 € HT. Selling that unit leaves three in stock and available.

## Finance screens

Finance follows money from the original documents through the books to the monthly returns. The owner adds
or imports records on the relevant page. Imports use fixed rules without AI or mailbox access. The owner
reviews possible duplicates and missing or uncertain fields before confirming. An unsupported invoice or
purchase document can be entered by hand.

Financial originals and their replacements stay in the shared file library. A successful replacement becomes
current for that purpose and preserves the earlier versions and any other proofs on the record. A failed
upload leaves the current document intact and is reported separately from a missing document. Sales
invoices, purchase evidence, filing receipts and payment proofs accept PDF, JPEG and PNG. Bank statements
accept PDF only.

The first release excludes automatic bank connections, external reminders, time tracking and a profitability
page. The books export to a spreadsheet. Bringing old books across is a one-off operation through MCP, with a
check of collection dates and totals, without a spreadsheet import screen.

### Comptabilité

**Vue d’ensemble** opens on all activities for the current month or all years, as chosen in Display.
Six figures follow the selected period and activity. The chart switches between collected turnover excluding
VAT (CA HT), net income and payments. Selecting a year shows its months. Switching series keeps the period.
Recent collections lead to the linked invoice when available.

- **CA HT** counts receipts by collection date. **À encaisser** opens the invoices behind the outstanding TTC.
- **Revenu net** shows the monthly average and opens a breakdown with a ring chart of costs. From collected HT
  it deducts professional purchases less recoverable VAT, social contributions, training and any final income
  tax payment, each once. Shared purchases count once overall. Activity results flag unallocated costs. The
  charges come from the Urssaf filings. The breakdown flags unfiled periods and missing amounts.
- **TVA** and **Urssaf** show actual payments by debit date. For one activity these figures and the chart
  show VAT collected before deductions and Urssaf charges attributable to the activity from the filings for the
  period. Selecting all activities restores the payments.
- **Cotisations / CA HT** divides social contributions by declared HT for filed periods only. Without a filing
  there is no ratio. Opening it shows the selected activities by declaration period, with training and final
  tax listed separately and excluded from the ratio.

**À traiter** belongs only to this overview. It lists pending actions across activities, including in-app
reminders at the start of the month. Overdue invoices, purchases missing evidence and unclassified movements
open their filtered lists. Returns to prepare or pay open the relevant month and authority. Completed actions
drop out. With nothing pending the overview says so.

**Achats** records a payment even when the supplier document is still missing. A TTC payment without a
breakdown has unknown HT and VAT. Adding the missing document completes the same entry. The register
shows whether a deduction is still available and the return on which it was taken. Correcting a purchase
keeps earlier entries. Search, filters and proof export cover all matching pages.

### Factures

Invoices belong to Comptabilité. Issue and collection periods filter independently. The receipts book is an
export of collections for the selected period. Each invoice keeps its source, reference, customer, activity,
lines, totals and issue date. The owner can zoom and print the read-only original, inspect payments and
record a full or partial collection. Each collection appears once in the receipts book and reduces the
balance. Linking an older invoice preserves existing collections. Credit notes refer to the original
invoice. Issue, collection and VAT liability dates are distinct.

### Banque

Account summaries and searchable movements share one page. The total balance compares with the previous
month end. Monthly inflows, outflows and balances are available by account and across accounts. A statement
preview shows the account, currency, dates, signed amounts, balance checks, rejected lines and possible
overlaps. Distinct same-day payments can both be kept. The owner can inspect a movement, its statement and
its linked document.

Confirming a credit against an unpaid invoice collects the remaining balance on the bank date and links
the receipt in one operation. For a single paid euro charge in a
[Shopify Payments transaction CSV](https://help.shopify.com/en/manual/payments/shopify-payments/payouts/view-details),
the owner can confirm the corresponding credit. The receipt matches the order total. The statement keeps the
net credit and the breakdown shows the fee. Ambiguous and grouped payouts stay unmatched.

The owner checks suggested matches and their reasons or chooses records manually. Ambiguous or partial
matches need review and allocations must balance before confirmation. Matching an existing receipt, purchase
or settlement never records it twice. An expense created from a debit keeps its exact total. Ignoring or
unlinking a movement keeps the bank line and allows a return to « À classer ». Account identities need
confirmation before automatic classification. Transfers to savings reserves, personal withdrawals and owner
contributions leave business income unchanged.

### Déclarations

Amounts to copy and outstanding actions for the last completed month accompany a searchable table of
returns. Each row shows the period, authority, status, filing date, payment date and declared amount. Filter
by authority, year, month and status. Going back to the list restores the query, filters and page.

The last completed month is prepared once per applicable obligation, even when the amount is zero.
Urssaf starts with the month the business began and TVA with the month VAT liability began. Unknown dates that
affect preparation need review. Earlier returns remain in the list. The owner can add an applicable earlier
month on demand. Adding it again opens the existing return for that month and authority.

Each row opens its own return. Each official field has one labelled company amount to copy without a currency
symbol. Its detail breaks the figure down by activity and opens the source records read-only. Returning restores
the same group, position and focus. Unresolved cases stay visible before the return is ready.

- **TVA** estimates sales from payments collected during the period across all activities, before platform fees.
  A1 and 08 show HT bases, with VAT in the detail for 08. Boxes 19 and 20 show deductible VAT on equipment and
  other purchases respectively. Check eligibility dates and prior periods.
  The separate estimate shows VAT due on sales, deductible VAT from the purchase register, applicable credit
  and the estimated amount due or credit. Omit totals calculated by the portal from the copy list.
- **Urssaf** prepares one amount to declare per fiscal category, based on turnover collected in the month
  excluding VAT. Each amount shows its activities and receipts. Receipts from unassigned activities stay visible
  for review.

Sales known to predate VAT liability stay in the books and out of CA3, even if collected later. They need no
zero-VAT reason. From the start date, a sale without VAT needs a reason on its invoice or standalone receipt.
The owner can complete the reason during CA3 review. Source previews stay read-only and originals are preserved.
Zero VAT, unreadable VAT or a foreign address alone cannot establish a CA3 box. Sales with unresolved treatment
stay visible for review and out of any box whose treatment is unconfirmed.

The owner records the filing date after filing on the official portal. The return keeps the declared figures
and supporting lines, along with the information used to prepare the filing. The return shows differences after
changes to the books or business settings while preserving the original filing. For Urssaf, the owner records
the reported amounts for social contributions, training and any final income tax. The breakdown distinguishes
missing amounts from reported zeros.

The amount paid and its date are recorded separately. An amount due stays open until payment is confirmed.
A zero balance creates no payment task. A VAT credit has its own follow-up and date. New filings require an
attached return. Payment proof remains optional. The owner can reopen or replace either proof.

### Acceptance

- Import an invoice issued on 3 March for 120 € TTC and due on 31 March. On 1 April it opens from overdue
  invoices with the original and 120 € outstanding. The book has no receipt. Record collection on 4 April
  and match the bank credit. The balance clears and the book shows one April receipt.
- A purchase paid in December for 60 € TTC has 10 € of VAT retained for April in box 20. Open the missing
  proof warning, attach the supplier invoice and download April evidence. The invoice is included, the
  December payment date stays unchanged and the April return traces the 10 € to that purchase.
- Open a quiet completed month after the business starts and before VAT liability begins. A zero Urssaf return
  appears automatically. Add an applicable earlier Urssaf month twice and open the same return both times.
- Collect a sale made before VAT liability began and leave it in the receipts book, outside the CA3 and its VAT
  review. Complete the missing VAT reason for a later sale during review. The return traces the treatment to
  the invoice or standalone receipt and preserves the original.
- Collect 100 € HT and 200 € HT in April from two activities in the same fiscal category. Urssaf prepares one
  amount of 300 € with both receipts. Attach the filing receipt and record an April return filed on 28 May with
  85 € of reported charges. The charges count in April. Confirm the 2 June debit and attach payment proof.
  June shows the payment. Correct an April receipt and reopen the April return. The difference appears alongside
  the unchanged filing and both proofs remain available.

## V2

Kept for after the first release:

- Authentication: added when the application is hosted outside the local network.
- Machine maintenance tracking (including carbon filters), printed hours counted by production, and a page per
  machine with its maintenance history and planning.
- Supervised time windows deciding when a print may start or run overnight; they belong to production planning.
- Stock alert thresholds set by the owner or based on consumption.
- Production, orders, resellers and carriers.
- Technical documents of materials and filaments (technical and safety data sheets, declarations of conformity),
  per brand for a material, gathered later into a product's technical file for EU compliance.
- Motion on interactions.

## Non-goals

- Several users, roles or accounts: the brand's owner is the only user.
- An online shop or marketplace integrations: the application is a back office, not a sales channel.
- Issuing invoices and filing returns in the first release. The owner uses external tools for both.
- A mobile application.
- Controlling the printers, such as sending them print jobs or reading their state.
