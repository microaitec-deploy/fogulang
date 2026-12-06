"""psycopg 3 against PostgreSQL: the same work as pg.fg.

    pip install "psycopg[binary]"
    FOGU_PG_URL=postgres://fogu:fogu@127.0.0.1:55432/fogu python bench/sql/pg.py

Prints the best of RUNS runs of each case, in ms. Connections in autocommit
mode, as fogu:sql runs each statement outside a transaction unless asked.
"""
import asyncio
import os
import time

import psycopg

URL = os.environ.get("FOGU_PG_URL", "postgres://fogu:fogu@127.0.0.1:55432/fogu")
RUNS = int(os.environ.get("RUNS", "5"))
db = psycopg.connect(URL, autocommit=True)
db.execute("DROP TABLE IF EXISTS bench_rows; CREATE TABLE bench_rows (id int PRIMARY KEY, name text, score float8, ok bool, n int8)")
db.execute("INSERT INTO bench_rows SELECT i, 'name ' || i, i * 0.5, i % 2 = 0, i * 1000 FROM generate_series(1, 50000) i")
db.execute("DROP TABLE IF EXISTS bench_ins; CREATE TABLE bench_ins (id int, name text, score float8)")


def best(name, work):
    low = float("inf")
    for _ in range(RUNS):
        t0 = time.monotonic()
        work()
        low = min(low, (time.monotonic() - t0) * 1000)
    print(f"{name} {round(low, 1)}")


def point():
    for i in range(1, 5001):
        db.execute("SELECT id, name, score FROM bench_rows WHERE id = %s", (i,)).fetchone()


def insert():
    db.execute("TRUNCATE bench_ins")
    for i in range(2000):
        db.execute("INSERT INTO bench_ins VALUES (%s, %s, %s)", (i, "row", 1.5))


def insert_tx():
    db.execute("TRUNCATE bench_ins")
    with db.transaction():
        for i in range(2000):
            db.execute("INSERT INTO bench_ins VALUES (%s, %s, %s)", (i, "row", 1.5))


def rows():
    r = db.execute("SELECT id, name, score, ok, n FROM bench_rows").fetchall()
    assert len(r) == 50000
    # the same shape fogu:sql returns: one map per row
    cols = ("id", "name", "score", "ok", "n")
    [dict(zip(cols, x)) for x in r]


async def sleepers():
    # the connections are opened before the clock starts, as fogu:sql's pool
    # has them open after the first run
    conns = [await psycopg.AsyncConnection.connect(URL, autocommit=True) for _ in range(10)]
    low = float("inf")
    for _ in range(RUNS):
        t0 = time.monotonic()
        await asyncio.gather(*(c.execute("SELECT pg_sleep(0.2)") for c in conns))
        low = min(low, (time.monotonic() - t0) * 1000)
    for c in conns:
        await c.close()
    print(f"concurrent_10x200ms {round(low, 1)}")


best("point_select_x5000", point)
best("insert_x2000", insert)
best("insert_tx_x2000", insert_tx)
best("select_50000_rows", rows)
asyncio.run(sleepers())
db.execute("DROP TABLE bench_rows; DROP TABLE bench_ins")
