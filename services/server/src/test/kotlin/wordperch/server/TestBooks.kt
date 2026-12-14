package wordperch.server

import java.sql.Statement

/** Adds a book as the catalog would: a work and its only copy in [connection], under one ID. */
internal fun Statement.addBook(id: String, connection: String, series: Int, chapter: Int = 0) {
    execute("INSERT INTO library_series(id) VALUES('$id')")
    execute("""
        INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
        VALUES('$id','$id','$connection','$series','$chapter','origin',0)
    """)
}
