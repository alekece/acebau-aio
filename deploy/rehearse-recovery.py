"""One scheduled backup and isolated restore of synthetic Acebau data."""

import hashlib
import json
import os
import sched
import secrets
import shutil
import re
import subprocess
import time
import unittest
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile


def docker(*args, **kwargs):
    return subprocess.check_output(["docker", *args], **kwargs)


@contextmanager
def container(*args, **kwargs):
    cid = docker("run", "--rm", "-d", *args, **kwargs).decode().strip()
    try:
        yield cid
    finally:
        docker("stop", cid)


@contextmanager
def instance(storage, dump=None):
    password = secrets.token_hex(16)
    with container("-p", "127.0.0.1::5432", "-e", "POSTGRES_PASSWORD",
                   "postgres:19-alpine", env=dict(os.environ, POSTGRES_PASSWORD=password)) as db:
        for _ in range(150):
            if subprocess.call(["docker", "exec", db, "pg_isready", "-h", "127.0.0.1"],
                               stdout=subprocess.DEVNULL) == 0:
                break
            time.sleep(0.2)
        else:
            raise TimeoutError("PostgreSQL did not start")
        if dump:
            docker("exec", "-i", db, "pg_restore", "-U", "postgres", "-d", "postgres",
                   "--single-transaction", input=dump.read_bytes())

        address = docker("port", db, "5432").decode().strip()
        env = {"RUST_LOG": "info", "ACEBAU_DATABASE_URL": f"postgres://postgres:{password}@{address}/postgres"}
        with subprocess.Popen(["target/debug/acebau-api", "serve", "--storage-dir", storage,
                               "--port", "0"], env=env, stderr=subprocess.PIPE) as api:
            try:
                for line in api.stderr:
                    match = re.search(rb"listening.*127[.]0[.]0[.]1:(\d+)", line)
                    if match:
                        port = int(match[1])
                        break
                else:
                    raise RuntimeError("API did not start")

                def request(path, *args):
                    if api.poll() is not None:
                        raise RuntimeError("API stopped")
                    return subprocess.check_output([
                        "curl", "-q", "--noproxy", "*", "-fsS", "--max-time", "30",
                        f"http://127.0.0.1:{port}/api/{path}", *args,
                    ])

                yield db, request
            finally:
                api.terminate()


def seed(request):
    def post(path, **data):
        return json.loads(request(path, "-H", "Content-Type: application/json", "-d", json.dumps(data)))

    receipt = dict(collection_date="2020-04-04", customer="Synthetic buyer", origin="Store",
                   nature="Goods", activity="Design", payment_method="Card", net="500", vat="100", gross="600")
    entry = post("receipts", **receipt)
    post("purchases", supplier="Synthetic workshop", reference="TEST-7", issue_date="2020-04-10",
         payment_date="2020-04-18", category="Supplies", payment_method="Card",
         net="50", vat="10", other_taxes="0", gross="60", professional_share="1",
         vat_status="excluded", retained_vat="0")
    returns = post("declarations", period="2020-04-01")
    filing = next(row for row in returns if row["authority"] == "urssaf")
    path = f"declarations/{filing['id']}"
    post(path + "/filing", filing_date="2020-05-28", amount="85", figures=[dict(field="Goods", amount="500")])
    receipt.update(net="510", gross="610")
    post(f"receipts/{entry['id']}/corrections", reason="Balance", receipt=receipt)
    return path, f"receipts/{entry['id']}/history"


def checksums(bundle):
    return "".join(
        f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.relative_to(bundle)}\n"
        for path in sorted(bundle.rglob("*")) if path.is_file() and path.name != "SHA256SUMS"
    )


def backup(db, request, storage, vault, name):
    with TemporaryDirectory() as stage:
        bundle = Path(stage)
        (bundle / "records.dump").write_bytes(docker("exec", db, "pg_dump", "-Fc", "-U", "postgres", "postgres"))
        shutil.copytree(storage, bundle / "storage")
        for book in ("receipts", "purchases"):
            (bundle / f"{book}.xlsx").write_bytes(request(f"{book}/export"))
        (bundle / "SHA256SUMS").write_text(checksums(bundle))
        docker("cp", stage, f"{vault}:/incoming")
        docker("exec", "-w", "/incoming", vault, "sha256sum", "-c", "SHA256SUMS")
        docker("exec", vault, "mv", "/incoming", f"/{name}")


class Recovery(unittest.TestCase):
    def test_recovery(self):
        with container("--network", "none", "postgres:19-alpine", "sleep", "infinity") as vault, \
                TemporaryDirectory() as work:
            root = Path(work)
            storage = root / "storage"
            with instance(storage) as (db, request):
                filing, history = seed(request)
                proof = root / "proof.pdf"
                proof.write_bytes(b"%PDF-1.7 synthetic filing")
                request(filing + "/proofs/filing_receipt", "-F", f"file=@{proof}")

                def snapshot(get):
                    detail = json.loads(get(filing))
                    self.assertTrue(detail["sources_changed"])
                    self.assertEqual(detail["declaration"]["figures"], [dict(field="Goods", amount="500")])
                    evidence, = detail["declaration"]["filing_receipt_ids"]
                    content = get(f"files/{evidence}/content")
                    self.assertEqual(content, proof.read_bytes())
                    receipts = json.loads(get("receipts"))
                    purchases = json.loads(get("purchases"))
                    self.assertEqual(receipts["totals"]["gross"], "610")
                    self.assertEqual(purchases["totals"]["gross"], "60")
                    return receipts, purchases, json.loads(get(history)), detail, content

                before = snapshot(request)
                timer = sched.scheduler()
                timer.enter(0.1, 1, backup, (db, request, storage, vault, "first"))
                timer.run()
                docker("exec", vault, "touch", "/incoming")
                timer.enter(0.1, 1, backup, (db, request, storage, vault, "second"))
                with self.assertRaises(subprocess.CalledProcessError) as failure:
                    timer.run()
                self.assertEqual(failure.exception.cmd[:2], ["docker", "cp"])
                docker("exec", vault, "test", "!", "-e", "/second")
                self.assertEqual(snapshot(request), before)

            restored = root / "restored"
            docker("cp", f"{vault}:/first", restored)
            self.assertEqual(checksums(restored), (restored / "SHA256SUMS").read_text())
            for book, marker in (("receipts", b"Synthetic buyer"), ("purchases", b"Synthetic workshop")):
                with ZipFile(restored / f"{book}.xlsx") as workbook:
                    self.assertIsNone(workbook.testzip())
                    self.assertIn(marker, workbook.read("xl/sharedStrings.xml"))
            with instance(restored / "storage", restored / "records.dump") as (_, get):
                self.assertEqual(snapshot(get), before)


if __name__ == "__main__":
    unittest.main()
