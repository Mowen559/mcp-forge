import sqlite3
import json

conn = sqlite3.connect('runtime/airepo.db')
c = conn.cursor()
c.execute(\"SELECT name FROM airepo_services\")
print([r[0] for r in c.fetchall()])
