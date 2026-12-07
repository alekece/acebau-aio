# Specification

Acebau is a design brand that makes 3D-printed objects. This application is its back office. It has one user, the
brand's owner, who will also let AI assistants work with it through an MCP server.

The application is built one screen at a time. Each screen gets its own section below once the maintainer has
agreed its design; until then, this document only records the product's direction and the rules already decided.

## Principles

- **Real costs.** Every cost is calculated from current prices and exact quantities, so margins can be trusted.
  Production costs exclude VAT: the brand recovers VAT on what it buys to produce.
- **Prices change.** Suppliers' prices move with promotions. Each priced item keeps its current price, used by
  every calculation, and a dated history of every price it has had, starting with its first.
- **Exact numbers.** Quantities and money are stored exactly with their unit and are only rounded for display.
- **The server decides.** Calculations and rules run in the API, so the web app and AI assistants always agree.

## Screens

Planned in this order, each one building on the previous ones:

1. **Machines and environments.** Printer models, the physical machines bought, and the environments they run in.
2. **Printed pieces, materials and filaments.** The parts and supplies a product is made of, with their prices.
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
- The **manufacturing cost** of a product is its materials, its printed pieces (filament and machine time
  included), and its manual labour at the labour rate of the environment it is made in.
- The **shipping cost** is its packaging, the carrier's price and the sales channel's fees.
- The retail price is set on the product and may be overridden by a variant. The reseller price is the retail
  price excluding VAT divided by a divider, 2.2 by default and adjustable per product.
- Each sales channel has its own target margin: direct sales above the website, the website above resellers.
- The loss factor and the overhead factor are global settings.

## Machines screen

One page, **Machines**, with three tabs: Machines, Models and Environments. Each tab is a table with a button to add
an item and, on each row, actions to edit and delete it. Adding and editing happen in a dialog; a deletion asks for
confirmation first and is permanent.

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

## Not planned yet

- Authentication: added when the application is hosted outside the local network.
- Machine maintenance tracking (including carbon filters), cumulated printing hours, and a page per machine with
  its maintenance history and planning.
- A page per model, with its photo and its machines, and a page per environment.
- Pagination of the machines table; a workshop has few machines.
- Supervised time windows deciding when a print may start or run overnight; they belong to production planning.
- Marketplace integrations.
