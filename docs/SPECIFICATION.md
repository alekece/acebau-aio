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
  prices, such as a material's best offer, is calculated when needed and has no history of its own; the stock will
  record what each purchase actually cost.
- **Exact numbers.** Quantities and money are stored exactly with their unit. A division that does not end, such as
  10 € for 3, is carried to ten decimal places; apart from that, values are rounded only for display.
- **The server decides.** Calculations and rules run in the API, so the web app and AI assistants always agree.

## Screens

Planned in this order, each one building on the previous ones:

1. **Machines and environments.** Printer models, the physical machines bought, and the environments they run in.
2. **Components.** The printed pieces, materials and filaments a product is made of, and the suppliers selling them.
3. **Product sheet.** Products, their variants and recipes, and the calculated cost, prices and margins.

Later: stock, production, orders, resellers, finance and product user manuals.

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
  - both multiplied by the overhead factor for unexpected expenses;
  - its share of the environment's fixed costs: the yearly fixed costs spread over the expected printing hours of
    the environment's machines.

### Products

- A **printed piece** takes a mass of filament and a printing time, both depending on the machine that prints it.
  Its cost is the filament's mass times its price per kilogram times the loss factor, plus the printing time times
  the machine's hourly cost.
- A product uses one default filament; a printed piece can override it.
- A material or a filament is priced at its best offer: the lowest unit price, or the lowest price per kilogram,
  among the places selling it. The stock will later record what each purchase actually cost.
- The **manufacturing cost** of a product is its materials, its printed pieces (filament and machine time
  included), and its manual labour at the labour rate of the environment it is made in.
- The **shipping cost** is its packaging, the carrier's price and the sales channel's fees.
- The retail price is set on the product and may be overridden by a variant. The reseller price is the retail
  price excluding VAT divided by a divider, 2.2 by default and adjustable per product.
- Each sales channel has its own target margin: direct sales above the website, the website above resellers.
- The loss factor and the overhead factor are global settings.

## Machines screen

One page, **Machines**, with three tabs: Machines, Models and Environments. Each tab is a table with a button to add
an item, a search field and, on each row, actions to edit and delete it. Clicking a column header sorts the table
by it, and a table longer than a page is shown a page at a time: 15 rows, set in the web app until a settings page
exists. Adding and editing happen in a dialog; a deletion asks for confirmation first and is permanent.

### Machines tab

- Columns: nickname, model, nozzle, environment, state, hourly cost and lifetime used.
- Fields: nickname, model, environment, purchase price, additional parts, nozzle diameter, purchase date and printed
  hours.
- A machine is available, in maintenance or broken. A new machine is available; clicking the state in the table
  changes it. Only an available machine can be used for production, but every machine shares its environment's
  fixed costs.
- The lifetime used is the machine's printed hours over its model's lifetime, as a percentage that can pass 100 %.
  It turns to a warning from a threshold set in the configuration, 80 % by default, and to an alert from 100 %.

### Models tab

- Columns: brand, name, average power, lifetime and number of machines.
- Fields: brand, name, average power (W or kW), lifetime in printing hours and yearly maintenance.
- Deleting a model deletes the machines that use it; the confirmation says so and lists them.

### Environments tab

- Columns: name, electricity price, utilization rate, fixed costs, labour rate and number of machines.
- Fields: name, electricity price per kWh, utilization rate, fixed costs (per month or per year) and labour rate per
  hour. Fixed costs default to zero.
- Deleting an environment deletes the machines in it; the confirmation says so and lists them.

### Acceptance

- Prices are entered and shown excluding VAT.
- A quantity can be entered in any unit its field offers and is kept exactly; switching the unit only changes how
  it is shown.
- Changing a price or a rate updates the hourly cost of every machine it affects.
- A confirmation listing many machines scrolls within the dialog.

## Components screen

One page, **Components**, with four tabs: Printed pieces, Materials, Filaments and Suppliers. Each tab is a table
like the Machines screen's: search, sorting by column, a button to add an item, and actions to edit and delete each
row. Clicking a printed piece, a material or a filament opens a side panel with what belongs to it; the row's edit
action only changes its own fields. On a small screen the panel takes the whole width.

### Printed pieces tab

- A printed piece is known by a unique reference made of the product, the piece and the size, such as
  `ONDRA-SOCLE-L`. Each size is its own piece, with its own file, versions and profiles; searching `ONDRA-SOCLE`
  finds every size.
- Columns: reference, current version, number of profiles, and the printing time and filament of its best
  profile: the best rated one, then the fastest.
- A piece without any profile shows a warning among its row's actions; clicking it adds a profile.
- Fields: reference, 3MF file and an optional description. Creating a piece makes its file the first version;
  editing it can replace the current version's file, for instance after a wrong upload. The panel shows the
  description above the versions. The piece's own fields are edited from the table's row action; its versions and
  profiles are managed in the panel.
- A piece keeps every **version** of its 3MF file, so an old piece can be reprinted, for instance to repair a
  customer's lamp. Adding a version makes it current; choosing a version in the panel makes it current at once. A
  version's file can be downloaded and viewed in 3D, to rotate, zoom and pan it.
- Each version has **print profiles**, one per machine model and nozzle diameter: the printing time, the filament mass
  of one piece, the most pieces that fit on a plate (one by default) and a quality rating from one to five stars. A full
  plate takes the time and filament of one piece times the pieces on it. A machine can print the piece only with a
  profile for its model and nozzle; among available machines, the best rated profile wins. Adding a version offers,
  ticked by default, to start from the previous version's profiles; unticked, its profiles are entered again.
- Deleting a piece deletes its versions, their files and their profiles.

### Materials tab

- A material is a supply that goes into a product, such as an E14 socket or a shipping box. Fields: name, category, unit
  and an optional description. The unit says how a product uses it: by the piece, the metre or the gram. Its panel shows
  the category under its name. A material has one category, shown as plain text; categories form a list that grows by
  typing a new one.
- Columns: name, category, best price per unit and number of offers.
- An **offer** says where to buy it: supplier, brand, lot price excluding VAT, quantity per lot in the material's unit,
  such as a 10 m roll, and link. The unit price is the lot price over the quantity per lot; the offer keeps both, so a
  cost multiplies by the quantity before dividing and stays exact. The best offer is found by comparing lot prices
  cross-multiplied by the other offer's quantity per lot; it is never stored, and each offer's price history records its
  lot price and quantity per lot. The panel lists the offers, each with its link and its actions.
- Deleting a material deletes its offers. Once products exist, the confirmation will also list the products using
  it.

### Filaments tab

- A filament is one colour of a brand's range, such as Elegoo PLA Matte Café, since colours of the same range can
  cost differently. Fields: brand, type, colour name, shade, shown as a swatch next to the colour, and an optional
  description.
- Columns: brand, type, colour, best price per kilogram and number of offers.
- Its panel shows the shade beside its name.
- An offer gives the supplier, the price per kilogram excluding VAT and the link; spools weigh one kilogram.

### Suppliers tab

- Fields: name, website, email, phone and note. The email and phone are checked once the field is left; the phone
  is grouped as it is typed and read as French without a country prefix.
- An offer can create a supplier by typing a new name.
- Deleting a supplier deletes its offers; the confirmation lists the materials and filaments they belonged to.

### Acceptance

- A piece's file is the 3MF model exported from the modelling software and keeps its name; a new version never
  replaces an older one's file.
- An item's own fields, its description included, are edited from the table's row action; a panel manages what
  belongs to the item, such as versions, profiles and offers.
- Sorting, searching and pagination work on the table of every tab of the Machines and Components screens.
- In every dialog, a required field is marked with an asterisk; the others are optional.

## Not planned yet

- Authentication: added when the application is hosted outside the local network.
- Machine maintenance tracking (including carbon filters), printed hours counted by production, and a page per
  machine with its maintenance history and planning.
- A page per model, with its photo and its machines, and a page per environment.
- Supervised time windows deciding when a print may start or run overnight; they belong to production planning.
- Marketplace integrations.
