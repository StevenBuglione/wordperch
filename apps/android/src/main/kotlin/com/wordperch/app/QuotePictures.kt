package com.wordperch.app

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import java.io.File

/**
 * Lends the quote card the reader chose to share to the app they share it with, read-only and only for that
 * share (the intent grants it). It serves the one picture in the cache and nothing else.
 */
class QuotePictures : ContentProvider() {
    override fun onCreate() = true

    private fun picture(uri: Uri): File? =
        if (uri.lastPathSegment == NAME) File(context?.cacheDir ?: return null, "quotes/$NAME").takeIf { it.isFile } else null

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor? {
        if (mode != "r") throw SecurityException("read only")
        val file = picture(uri) ?: throw java.io.FileNotFoundException(uri.toString())
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri): String? = if (uri.lastPathSegment == NAME) "image/png" else null

    // A sharing app may ask the picture's name and size before it reads it.
    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, args: Array<out String>?, sort: String?): Cursor? {
        val file = picture(uri) ?: return null
        return MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)).apply { addRow(arrayOf<Any>(NAME, file.length())) }
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?) = 0

    companion object {
        const val NAME = "quote.png"
        fun uri(packageName: String): Uri = Uri.parse("content://$packageName.quotes/$NAME")
    }
}
