# china-train

Train route planner for mainland China and Hong Kong at **https://train.deyaochen.com**: pick any two
stations (fuzzy search on name, pinyin, English name or initials) and a date; it lists every route worth taking, direct or
with any number of transfers, with live seats from **12306** (China Railway's official site). No
API key, no daily quota.

## How it works

- **Timetable** — `crawler/` (Rust) builds `public/timetable.json`: every station (12306's
  `station_name.js`) and every train with its stops and times. The train list comes from
  `search.12306.cn/search/v1/train/search` (≤200 results per keyword, so train-number prefixes are
  split digit by digit; it blocks an IP with HTTP 403 after a burst, hence the slow pace and
  backoff); each train's stops from `kyfw.12306.cn/otn/queryTrainInfo/query`. Two dates (a weekday
  and a weekend day) are crawled so weekend-only trains are in. 12306's own transfer planner
  (`lcquery`) is not used: it answers 没有查询到中转方案 for every route touching 香港西九龙.
- **Planner** — `lib/planner.ts`, in the browser: routes with any number of transfers, each at the
  same station or at another station of the same city (e.g. 福田 → 深圳北), keeping only routes no
  other route beats on departure, arrival and transfers together. Trip-based routing over the
  timetable taken as daily: from each departure at the origin, latest first, round k reaches the
  trains boarded after k transfers; a train already boarded at that stop or an earlier one, on that
  day or an earlier one, with no more transfers, is not boarded again, and nothing is followed that
  cannot beat a route already found (a lower bound: the least riding time from each station to the
  destination). That also ends the search, with no cap on transfers or days. Minimum change times
  and the longest wait at each change are settings on the page (defaults: 15 min in one station,
  60 min across town, wait ≤ 4 h).
- **Live seats** — `worker/index.ts`, a Cloudflare Worker, answers
  `GET /api/query?from=深圳坪山&to=深圳北&date=YYYY-MM-DD` → `{trains:[…]}` with the JSON endpoint
  12306's own search page uses (`kyfw.12306.cn/otn/leftTicket/query<X>`): it discovers the current
  path suffix and cookies from the search page, maps names to telecodes, parses the pipe-delimited
  rows (train_no @2, code @3, from/to telecodes @6/7, times @8/9, 商务座 @32, 一等座 @31, 二等座 @30,
  无座 @26) and keeps only rows whose boarding and alighting stations are the queried ones (12306
  also returns the rest of the city: 深圳北→香港西九龙 lists 福田 departures too). The page asks it for
  each leg; a train missing from the answer does not run that day, so the page plans again without
  that run of it (and asks for the new legs) until every route's trains run: the timetable takes
  every train as daily, and the route that does run may be one the missing train had beaten.
  12306 is reached directly from Cloudflare's network (no proxy).
- **Hosting** — one Worker with Workers Static Assets (`wrangler.jsonc`): the built page and
  `timetable.json` are served from Cloudflare's edge without running code; only `/api/*` runs the
  Worker. Route `train.deyaochen.com/*`; no workers.dev or preview hostnames.

- **检票口** — `/api/gate` asks 12306's own 检票口 query (`www.12306.cn/index/otn/index12306/queryTicketCheck`,
  the page 信息查询 → 检票口: one train at one station on one date, known days ahead; its field is named
  `trainPlatform` but holds the 检票口) and falls back to the stop's `wicket` in the stops 12306's WeChat
  mini-program lists (`mobile.12306.cn/wxxcx/wechat/main/travelServiceQrcodeTrainInfo`, filled in for trains
  running today), which also says whether a train runs (`/api/runs`). No 12306 source gives the platform (站台).
- **检票口 short forms** — `public/gate-labels.json`: per station telecode, 12306's exact 检票口 strings → a short
  form (`检票口10A、11A,10B、11B` → `10/11`), made in advance: `.github/workflows/gates.yml` (every Monday, or on a
  change to it) crawls both sources for every train with `crawler/src/bin/gates.rs` (`gates check` / `gates stops`,
  in parallel shards) and rebuilds the table with `gates labels`, a strict grammar that leaves strings naming floors,
  halls or waiting rooms alone; a changed table is committed and deployed. The page shows a string's short form
  only on an exact match, else 12306's own words.

## Deploy

`.github/workflows/deploy.yml`: every push to `main` builds and runs `wrangler deploy`; every Monday
03:17 Beijing time it crawls the timetable again (a push reuses the cached copy while it is under
7 days old and passes the coverage check). *Run workflow* with *recrawl* forces a fresh crawl.
The crawler requires 5,000 trains. Before replacing the cache, deployment also requires at least
80% of the larger of the cached train count and 9,585 (the week before the partial December 28
crawl). A larger drop triggers a workflow warning and keeps the cached timetable. Without a cached
copy the deployment fails and the live version stays in place.

Secret: `CLOUDFLARE_API_TOKEN` (token
`china-train-ci`: Workers Scripts Write + Account Settings Read, Workers Routes Write + Zone Read
on deyaochen.com).

## Develop

```bash
npm install
cargo run --release --manifest-path crawler/Cargo.toml -- public/timetable.json --seed crawler/seed-trains.json   # ~10 min
npm run dev        # the page; /api needs `npx wrangler dev` (run `npm run build` first)
npm run lint       # tsc for the page and the Worker
npm run build      # dist/
```

Cross-border G trains show `无座 --`.
