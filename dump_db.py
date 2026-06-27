import sqlite3

with open('db_dump.txt', 'w', encoding='utf-8') as f:
    conn = sqlite3.connect('d:/cloud/deepcloud/platform/ai-service-repository/runtime/airepo.db')
    cursor = conn.cursor()

    cursor.execute("SELECT name FROM sqlite_master WHERE type='table'")
    tables = cursor.fetchall()
    f.write(f"TABLES: {tables}\n")

    for t in tables:
        table_name = t[0]
        f.write(f"\nTABLE: {table_name}\n")
        cursor.execute(f"SELECT * FROM {table_name}")
        rows = cursor.fetchall()
        for row in rows:
            f.write(f"{row}\n")
