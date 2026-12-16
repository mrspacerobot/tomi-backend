# Dish photos

A suggestion can carry `photoUrl`, a photo of the finished dish for the menu cards. The owner reviews every photo
before a cook can see it, and the server sends one only when it fits the cook's version of the recipe.

## What the server sends

A suggestion carries `photoUrl` only when a record in `tomi.dish_photos`:

- is `approved` and published (`published_at` set),
- has the `recipe_fingerprint` of the recipe in the pinned graph: SHA-256 of the graph's compact recipe JSON, keys in
  order (`dish_photos::fingerprint`). A graph update that changes the recipe makes the photo stale, and it is not
  sent until a photo of the new version is published,
- and every food in its `shows` is in the cook's adapted recipe. `shows` holds every food line of the recipe,
  optional parts included, so a swap or a left-out part means no photo: the plate could show food the cook avoids.

The URL is the public object `<SUPABASE_URL>/storage/v1/object/public/dish-photos/<sha256>.webp`. The app downloads
it directly. A missing, stale or unusable photo leaves the recipe card as it was.

## Making and publishing photos: `scripts/photos`

The owner runs this from a checkout with the pinned graph fetched (`./scripts/fetch-graph.sh`), `psql` on the path,
`DATABASE_URL` set to the database the API uses and `SUPABASE_URL` to its project. Photos live only in the public
`dish-photos` bucket, named by the SHA-256 of their bytes; nothing is kept in the checkout.

1. `./scripts/photos plan` lists the dishes with no photo, the photos waiting for review, and the approved ones not
   yet published. Run it after every graph update.
2. Make a square WebP of the dish, for example with Codex's image generation and
   `cwebp -q 85 -resize 1024 1024 photo.png -o photo.webp`. Then, with `SUPABASE_SECRET_KEY` set,
   `./scripts/photos add --recipe <id> --webp photo.webp --prompt-file prompt.txt --model "<generator>"` uploads it
   without replacing anything, downloads it back from its public URL and checks its hash, and only then records it
   as `generated`, with the dish's foods as `shows` and the prompt and generator as its provenance.
3. `./scripts/photos review` writes a review page that loads each photo from the bucket. Check each plate against
   its food list, approve or reject, and download the decisions. Reject a photo that shows food the list does not
   name.
4. `./scripts/photos decide dish-photo-decisions.json` records each decision with the reviewer's name and the time.
   A decided photo keeps its first decision.
5. `./scripts/photos publish` checks that the bucket still serves each approved photo of a current recipe intact and
   sets `published_at`. One photo is published per recipe version; older published records stay for a graph
   rollback.

A photo in the bucket is reachable only by its 64-character hash until a suggestion names it, and the app is sent
only published ones. The secret key and the database URL are read from the environment for the one command and
never written to a file. The app has no write access and no table access.

`scripts/tests/photos.py` runs every step against a throwaway database and a stand-in for Supabase Storage.
