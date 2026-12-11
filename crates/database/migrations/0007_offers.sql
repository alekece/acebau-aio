-- Where to buy an item, a material, and at what price: its supplier, brand, link, lot price excluding VAT and
-- quantity per lot in the item's unit. An offer belongs to exactly one item, through one column per kind of item.
-- Deleting its item or its supplier deletes the offer.
CREATE TABLE offers (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    material_id bigint REFERENCES materials ON DELETE CASCADE,
    supplier_id bigint NOT NULL REFERENCES suppliers ON DELETE CASCADE,
    brand text,
    link text,
    lot_price numeric NOT NULL CHECK (lot_price >= 0),
    quantity_per_lot numeric NOT NULL CHECK (quantity_per_lot > 0),
    CHECK (num_nonnulls(material_id) = 1)
);

CREATE INDEX offers_material_id ON offers (material_id);
CREATE INDEX offers_supplier_id ON offers (supplier_id);

-- Every lot price and quantity per lot an offer has had, from its first, each with the day it took them; deleting
-- the offer deletes its history.
CREATE TABLE offer_prices (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    offer_id bigint NOT NULL REFERENCES offers ON DELETE CASCADE,
    changed_on date NOT NULL DEFAULT CURRENT_DATE,
    lot_price numeric NOT NULL CHECK (lot_price >= 0),
    quantity_per_lot numeric NOT NULL CHECK (quantity_per_lot > 0)
);

CREATE INDEX offer_prices_offer_id ON offer_prices (offer_id);
