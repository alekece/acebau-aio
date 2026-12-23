"""Rehearse only the bundled synthetic receipts, in a disposable local database."""

import base64
import io
import json
import re
import secrets
import subprocess
import tempfile
import time
import unittest
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from contextlib import ExitStack, contextmanager
from decimal import Decimal
from itertools import count
from pathlib import Path


@contextmanager
def local_mcp():
    with ExitStack() as cleanup:
        def docker(*args):
            return subprocess.check_output(["docker", *args], text=True).strip()

        password = secrets.token_hex(16)
        container = docker("run", "--rm", "-d", "-p", "127.0.0.1::5432",
                           "-e", f"POSTGRES_PASSWORD={password}", "postgres:19-alpine")
        cleanup.callback(docker, "stop", container)
        address = docker("port", container, "5432/tcp")
        for _ in range(60):
            if subprocess.call(["docker", "exec", container, "pg_isready", "-h", "127.0.0.1"],
                               stdout=subprocess.DEVNULL) == 0:
                break
            time.sleep(0.5)
        else:
            raise TimeoutError("PostgreSQL did not start")

        storage = cleanup.enter_context(tempfile.TemporaryDirectory())
        api = cleanup.enter_context(subprocess.Popen(
            ["target/debug/acebau-api", "serve", "--port", "0", "--storage-dir", storage],
            env={"ACEBAU_DATABASE_URL": f"postgres://postgres:{password}@{address}/postgres",
                 "RUST_LOG": "info"}, stderr=subprocess.PIPE, text=True))
        cleanup.callback(api.terminate)
        for line in api.stderr:
            match = re.search(r"127\.0\.0\.1:\d+", line)
            if "listening" in line and match:
                break
        else:
            raise RuntimeError("API did not start")

        mcp = cleanup.enter_context(subprocess.Popen(
            ["target/debug/acebau-mcp", "--api-url", "http://" + match[0], "stdio"],
            env={"RUST_LOG": "warn"}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True))
        cleanup.callback(mcp.terminate)

        def rpc(method, params, **fields):
            message = dict(jsonrpc="2.0", method=method, params=params, **fields)
            print(json.dumps(message), file=mcp.stdin, flush=True)
            if "id" in fields:
                response = json.loads(mcp.stdout.readline())
                if "error" in response:
                    raise RuntimeError(response["error"])
                return response["result"]

        rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                           "clientInfo": {"name": "rehearsal", "version": "1"}}, id=1)
        rpc("notifications/initialized", {})

        ids = count(2)

        def call(name, **arguments):
            result = rpc("tools/call", {"name": name, "arguments": arguments}, id=next(ids))
            if result.get("isError"):
                raise RuntimeError(result["content"])
            return result["structuredContent"]["body"]

        yield call


def rows(workbook):
    """The two fixtures use text cells, inline in the source and shared in the export."""
    with zipfile.ZipFile(workbook) as archive:
        strings = []
        if "xl/sharedStrings.xml" in archive.namelist():
            strings = [s.findtext("{*}t") for s in ET.fromstring(archive.read("xl/sharedStrings.xml"))]
        sheet = ET.fromstring(archive.read("xl/worksheets/sheet1.xml"))
        records = []
        for row in sheet.findall(".//{*}row"):
            cells = {}
            for cell in row:
                column = cell.get("r")[0]
                if cell.get("t") == "s":
                    cells[column] = strings[int(cell.findtext("{*}v"))]
                else:
                    cells[column] = cell.findtext("{*}is/{*}t")
            records.append(cells)
        return records


def preview():
    activities = {"Studio": "Design", "Shop": "Sales"}
    receipts = {}
    exceptions = []
    for line, row in enumerate(rows(Path(__file__).with_name("synthetic.xlsx"))[1:], 2):
        reference, date, activity, net, vat, gross = (row[c] for c in "ABCDEF")
        if activity not in activities:
            exceptions.append((line, reference, "unresolved activity " + activity))
            continue
        receipt = dict(reference=reference, collection_date=date, activity=activities[activity],
                       net=net, vat=vat, gross=gross, issue_date=None, vat_date=None,
                       customer="Synthetic", origin="Legacy", nature="Sale", payment_method="Card")
        if reference in receipts:
            if receipts[reference] != receipt:
                raise ValueError(f"Conflicting source reference {reference}")
            exceptions.append((line, reference, "duplicate"))
        else:
            receipts[reference] = receipt
    return receipts, exceptions


def totals(entries):
    groups = defaultdict(lambda: [0, Decimal(0), Decimal(0), Decimal(0)])
    for _, date, activity, *amounts in entries:
        group = groups[date[:7], activity]
        group[0] += 1
        for index, value in enumerate(amounts, 1):
            group[index] += Decimal(value)
    return dict(groups)


class Rehearsal(unittest.TestCase):
    def test_receipts(self):
        with local_mcp() as call:
            for run in (1, 2):
                receipts, exceptions = preview()
                self.assertEqual(exceptions, [(3, "OLD-01", "duplicate"),
                                              (7, "OLD-05", "unresolved activity Other")])
                print("Preview", run, exceptions, flush=True)
                book = call("list_receipts")["page"]
                self.assertEqual(len(book["records"]), book["total"])
                existing = {row["reference"]: row for row in book["records"]}
                created = []
                for ref, receipt in receipts.items():
                    if ref in existing:
                        self.assertEqual({key: existing[ref].get(key) for key in receipt}, receipt)
                    else:
                        call("create_receipt", request_body=receipt)
                        created.append(ref)
                self.assertEqual(created, ["OLD-01", "OLD-02", "OLD-03", "OLD-04"] if run == 1 else [])
                print("Created", created, "already present", sorted(existing))

                self.check_export(call("export_receipts", language="en"), receipts)

    def check_export(self, export, receipts):
        _, *records, total = rows(io.BytesIO(base64.b64decode(export["content"])))
        expected = [(ref, r["collection_date"], r["activity"], r["net"], r["vat"], r["gross"])
                    for ref, r in receipts.items()]
        actual = [tuple(r[c] for c in "EFLNOP") for r in records]
        groups = totals(actual)
        print("Period / activity / count / HT / VAT / TTC")
        for key, amounts in sorted(groups.items()):
            print(*key, *amounts)
        self.assertEqual(groups, totals(expected))
        self.assertCountEqual(actual, expected)
        self.assertEqual([Decimal(total[c]) for c in "NOP"],
                         [Decimal("85.10"), Decimal("17.02"), Decimal("102.12")])


if __name__ == "__main__":
    unittest.main()
