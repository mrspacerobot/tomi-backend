#!/usr/bin/env python3
"""Tests scripts/photos end to end: a throwaway database with every migration, and a stand-in for Supabase Storage."""

import hashlib
import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
import urllib.parse

ROOT = Path(__file__).resolve().parent.parent.parent
ADMIN_URL = os.environ.get("DATABASE_URL", "postgres://postgres:postgres@localhost:5432/postgres")
EGGS = "recipe/soft-scrambled-eggs"
TOAST = "recipe/toast"
EGG_PRINT = "a" * 64
TOAST_PRINT = "b" * 64
DISHES = [
    {"recipe": EGGS, "title": "Soft scrambled eggs", "recipeFingerprint": EGG_PRINT,
     "shows": [{"id": "ingredient/egg", "name": "Egg"}, {"id": "preparation/brown-butter", "name": "Brown butter"}]},
    {"recipe": TOAST, "title": "Toast", "recipeFingerprint": TOAST_PRINT,
     "shows": [{"id": "ingredient/bread", "name": "Bread"}]},
]


def webp(text):
    body = b"WEBPVP8 " + text.encode()
    return b"RIFF" + len(body).to_bytes(4, "little") + body


def name_of(data):
    return hashlib.sha256(data).hexdigest() + ".webp"


class Storage(http.server.BaseHTTPRequestHandler):
    """Supabase Storage as far as the publisher uses it: create an object once, serve it publicly."""

    objects = {}
    served_wrong = False
    uploads = []

    def do_POST(self):
        path = urllib.parse.urlparse(self.path).path
        assert self.headers["Authorization"] == "Bearer test-secret" and self.headers["x-upsert"] == "false"
        name = path.removeprefix("/storage/v1/object/dish-photos/")
        data = self.rfile.read(int(self.headers["Content-Length"]))
        Storage.uploads.append(name)
        status = 409 if name in Storage.objects else 200
        Storage.objects.setdefault(name, data)
        self.send_response(status)
        self.end_headers()

    def do_GET(self):
        name = urllib.parse.urlparse(self.path).path.removeprefix("/storage/v1/object/public/dish-photos/")
        if name not in Storage.objects:
            self.send_response(404)
            self.end_headers()
            return
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"changed" if Storage.served_wrong else Storage.objects[name])

    def log_message(self, *_):
        pass


def psql(url, *args, query=None):
    command = ["psql", url, "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", *args]
    return subprocess.run(command, input=query, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()


class Photos(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.database = f"tomi_photos_test_{os.getpid()}"
        psql(ADMIN_URL, "-c", f"create database {cls.database}")
        cls.url = ADMIN_URL.rsplit("/", 1)[0] + "/" + cls.database
        for migration in sorted((ROOT / "migrations").glob("*.sql")):
            psql(cls.url, "-f", str(migration))
        cls.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Storage)
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        psql(ADMIN_URL, "-c", f"drop database {cls.database}")

    def setUp(self):
        psql(self.url, "-c", "delete from tomi.dish_photos")
        Storage.objects, Storage.uploads, Storage.served_wrong = {}, [], False
        self.work = Path(tempfile.mkdtemp())
        (self.work / "dishes.json").write_text(json.dumps(DISHES))
        (self.work / "prompt.txt").write_text("A plate of soft scrambled eggs.\n")

    def run_photos(self, *args, ok=True):
        port = self.server.server_address[1]
        env = {**os.environ, "DATABASE_URL": self.url, "DISH_PHOTOS_DISHES": str(self.work / "dishes.json"),
               "DISH_PHOTOS_REVIEW": str(self.work / "review.html"), "SUPABASE_URL": f"http://127.0.0.1:{port}/",
               "SUPABASE_SECRET_KEY": "test-secret"}
        result = subprocess.run([str(ROOT / "scripts/photos"), *args], env=env, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True)
        self.assertEqual(result.returncode == 0, ok, result.stdout)
        return result.stdout

    def add(self, recipe, text, ok=True):
        image = self.work / f"{text}.webp"
        image.write_bytes(webp(text))
        self.run_photos("add", "--recipe", recipe, "--webp", str(image), "--prompt-file",
                        str(self.work / "prompt.txt"), "--model", "test model", ok=ok)
        return name_of(webp(text))

    def row(self, name):
        return json.loads(psql(self.url, query=f"select row_to_json(p) from tomi.dish_photos p"
                                               f" where object_name = '{name}';"))

    def decide(self, reviewer, decisions):
        file = self.work / "decisions.json"
        file.write_text(json.dumps({"reviewer": reviewer, "decisions": decisions}))
        return self.run_photos("decide", str(file))

    def decision(self, name, verdict, recipe=EGGS, fingerprint=EGG_PRINT):
        return {"recipe": recipe, "file": name, "recipeFingerprint": fingerprint, "decision": verdict}

    def publish(self, ok=True):
        return self.run_photos("publish", ok=ok)

    def test_a_photo_is_uploaded_and_recorded_once_as_generated_with_every_food_of_its_dish(self):
        name = self.add(EGGS, "eggs")
        again = self.run_photos("add", "--recipe", EGGS, "--webp", str(self.work / "eggs.webp"), "--prompt-file",
                                str(self.work / "prompt.txt"), "--model", "test model")
        row = self.row(name)
        self.assertEqual((row["status"], row["recipe_fingerprint"]), ("generated", EGG_PRINT))
        self.assertEqual(row["shows"], ["ingredient/egg", "preparation/brown-butter"])
        self.assertEqual(row["prompt"], "A plate of soft scrambled eggs.")
        self.assertIn("already recorded", again)
        self.assertEqual(Storage.objects[name], webp("eggs"))
        self.assertEqual(Storage.uploads, [name, name])

    def test_a_photo_the_bucket_serves_differently_is_not_recorded(self):
        Storage.served_wrong = True
        self.add(EGGS, "eggs", ok=False)
        self.assertEqual(psql(self.url, query="select count(*) from tomi.dish_photos;"), "0")

    def test_only_a_webp_of_a_pinned_dish_is_recorded(self):
        (self.work / "photo.png").write_bytes(b"\x89PNG not a webp")
        (self.work / "eggs.webp").write_bytes(webp("eggs"))
        prompt = ["--prompt-file", str(self.work / "prompt.txt"), "--model", "m"]
        self.run_photos("add", "--recipe", EGGS, "--webp", str(self.work / "photo.png"), *prompt, ok=False)
        self.run_photos("add", "--recipe", "recipe/alioli", "--webp", str(self.work / "eggs.webp"), *prompt, ok=False)
        self.assertEqual(psql(self.url, query="select count(*) from tomi.dish_photos;"), "0")

    def test_the_plan_counts_each_dish_by_its_best_photo(self):
        self.add(EGGS, "eggs")
        self.assertIn("no photo: 1\n  recipe/toast", self.run_photos("plan"))
        self.assertIn("waiting for review: 1\n  recipe/soft-scrambled-eggs", self.run_photos("plan"))
        psql(self.url, query=f"update tomi.dish_photos set recipe_fingerprint = '{'c' * 64}';")
        self.assertIn("no photo: 2", self.run_photos("plan"))

    def test_the_review_page_lists_the_current_photos_waiting_for_review_with_food_names(self):
        waiting = self.add(EGGS, "eggs")
        decided = self.add(TOAST, "toast")
        self.decide("Dylan", [self.decision(decided, "reject", TOAST, TOAST_PRINT)])
        self.run_photos("review")
        page = (self.work / "review.html").read_text()
        data = json.loads(page.split('type="application/json">', 1)[1].split("</script>", 1)[0])
        self.assertEqual(data, [{"recipe": EGGS, "title": "Soft scrambled eggs", "file": waiting,
                                 "url": f"http://127.0.0.1:{self.server.server_address[1]}/storage/v1/object/public/dish-photos/{waiting}",
                                 "recipeFingerprint": EGG_PRINT, "foods": ["Brown butter", "Egg"]}])

    def test_a_decision_is_recorded_once_with_its_reviewer(self):
        name = self.add(EGGS, "eggs")
        self.assertIn("1 of 1", self.decide("Dylan", [self.decision(name, "approve")]))
        self.assertIn("0 of 1", self.decide("Someone else", [self.decision(name, "reject")]))
        row = self.row(name)
        self.assertEqual((row["status"], row["reviewed_by"]), ("approved", "Dylan"))
        self.assertIsNotNone(row["reviewed_at"])

    def test_decisions_without_a_reviewer_change_nothing(self):
        name = self.add(EGGS, "eggs")
        file = self.work / "nameless.json"
        file.write_text(json.dumps({"reviewer": " ", "decisions": [self.decision(name, "approve")]}))
        self.run_photos("decide", str(file), ok=False)
        self.assertEqual(self.row(name)["status"], "generated")

    def test_only_approved_current_photos_are_checked_and_marked_published(self):
        approved = self.add(EGGS, "eggs")
        rejected = self.add(TOAST, "toast")
        self.decide("Dylan", [self.decision(approved, "approve"), self.decision(rejected, "reject", TOAST, TOAST_PRINT)])
        self.assertIn("1 published", self.publish())
        self.assertIsNotNone(self.row(approved)["published_at"])
        self.assertIsNone(self.row(rejected)["published_at"])
        self.assertIn("0 published", self.publish())

    def test_an_object_already_in_the_bucket_is_kept_and_recorded(self):
        Storage.objects[name_of(webp("eggs"))] = webp("eggs")
        name = self.add(EGGS, "eggs")
        self.assertEqual(self.row(name)["status"], "generated")

    def test_a_photo_missing_from_the_bucket_is_not_published(self):
        name = self.add(EGGS, "eggs")
        self.decide("Dylan", [self.decision(name, "approve")])
        del Storage.objects[name]
        self.assertIn("not served as uploaded", self.publish(ok=False))
        self.assertIsNone(self.row(name)["published_at"])

    def test_a_photo_the_bucket_serves_differently_is_not_published(self):
        name = self.add(EGGS, "eggs")
        self.decide("Dylan", [self.decision(name, "approve")])
        Storage.served_wrong = True
        self.assertIn("not served as uploaded", self.publish(ok=False))
        self.assertIsNone(self.row(name)["published_at"])

    def test_a_photo_of_an_older_recipe_version_is_not_published(self):
        name = self.add(EGGS, "eggs")
        self.decide("Dylan", [self.decision(name, "approve")])
        (self.work / "dishes.json").write_text(json.dumps([{**DISHES[0], "recipeFingerprint": "c" * 64}]))
        self.assertIn("0 published", self.publish())


if __name__ == "__main__":
    result = unittest.main(argv=[sys.argv[0], "-q"], exit=False).result
    sys.exit(0 if result.wasSuccessful() else 1)
