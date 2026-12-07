# Specification

Acebau is a design brand that makes 3D-printed objects. This application replaces the spreadsheets used to run it:
describing machines, parts and products, calculating what each product really costs, and later following stock,
production, orders and administration. It has one user, the brand's owner, who will also let AI assistants work
with it through an MCP server.

The application is built one screen at a time. Each screen gets its own section below once the maintainer has
agreed its design; until then, this document only records the product's direction and the rules already decided.

## Principles

- **Real costs.** Every cost is calculated from current prices and exact quantities, so margins can be trusted
  without opening a spreadsheet. Production costs exclude VAT: the brand recovers VAT on what it buys to produce.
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

These rules come from the spreadsheets being replaced and are refined by each screen's design.

### Machines and environments

- A **machine model** is described once: brand, name, average power and expected lifetime.
- A **machine** is one physical printer of a model, with its own purchase price, since the same model can be
  bought at different prices.
- An **environment** is a place machines run in, such as the home workshop or a future factory. It sets the
  electricity price and the utilization rate: the share of time its machines are expected to print.
- A machine's hourly cost is its electricity consumption at the environment's price, plus its purchase and
  maintenance spread over its expected printing hours, multiplied by an overhead factor for unexpected expenses.

### Products

- A **printed piece** takes a mass of filament and a printing time, both depending on the machine that prints it.
  Its cost is the filament's mass times its price per kilogram times the loss factor, plus the printing time times
  the machine's hourly cost.
- A product uses one default filament; a printed piece can override it.
- The **manufacturing cost** of a product is its materials, its printed pieces (filament and machine time
  included), and its manual labour at the hourly labour rate.
- The **shipping cost** is its packaging, the carrier's price and the sales channel's fees.
- The retail price is set on the product and may be overridden by a variant. The reseller price is the retail
  price excluding VAT divided by a divider, 2.2 by default and adjustable per product.
- Each sales channel has its own target margin: direct sales above the website, the website above resellers.
- The loss factor, the overhead factor and the labour rate are global settings.

## Not planned yet

- Authentication: added when the application is hosted outside the local network.
- Machine maintenance tracking.
- Supervised time windows deciding when a print may start or run overnight; they belong to production planning.
- Marketplace integrations.
