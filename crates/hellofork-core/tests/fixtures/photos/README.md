# Photo service responses

Responses for the Photos service tests (`src/photos/`), so the tests never touch the network.

The cloud session that built ticket #6 couldn't reach `api.pexels.com` or `api.openverse.org` (its network policy
refused both), so these were written by hand from each API's documented response shape (Pexels `GET /v1/search`,
Openverse `GET /v1/images/`), keeping every field the real responses carry. To replace them with real recordings:

```bash
curl -s -H "Authorization: $PEXELS_KEY" 'https://api.pexels.com/v1/search?query=chicken+tacos&orientation=landscape&per_page=10' > pexels_search.json
curl -s 'https://api.openverse.org/v1/images/?q=chicken+tacos&page_size=20&aspect_ratio=wide&category=photograph' > openverse_search.json
```

The tests then still pass as long as the first landscape result is the one they expect: update the expected values.
