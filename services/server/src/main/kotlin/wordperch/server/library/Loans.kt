package wordperch.server.library

import kotlinx.serialization.Serializable
import java.sql.Connection
import java.sql.ResultSet
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.UUID

/** A loan as the borrower sees it: who lent the book and until when, in epoch seconds. [canRenew] until it's renewed once. */
@Serializable internal data class BorrowedLoan(val id: String, val lender: String, val dueAt: Long, val canRenew: Boolean)

/** A loan as the lender sees it: who has the book and until when. Nothing of the borrower's reading. */
@Serializable internal data class LentLoan(val id: String, val borrower: String, val dueAt: Long)

/** A household reader the lender may lend a book to. */
@Serializable internal data class LoanCandidate(val id: String, val name: String)

/**
 * Lending for one book, as one reader sees it (#100): their own loan of it, or the loans they made of it and whom
 * else they could lend it to. [enabled] is the owner's switch for the household.
 */
@Serializable internal data class BookLoans(
    val enabled: Boolean,
    val borrowed: BorrowedLoan? = null,
    val lent: List<LentLoan> = emptyList(),
    val candidates: List<LoanCandidate> = emptyList(),
)

@Serializable internal data class LendInput(val borrower: String)

/**
 * Loans between readers in the household (#100): read access to one work for [DAYS] days, renewable once. A loan
 * names the work ID (#90), so it holds whichever library's copy the lender opens. The borrower's notes, position
 * and confirmed reading are keyed by their own reader and the work or edition, never by the loan, so they outlive it.
 *
 * Every function takes the caller's connection, so a loan changes in the same transaction as what it's checked
 * against. Times are epoch seconds.
 */
internal object Loans {
    const val DAYS = 21L
    const val SECONDS = DAYS * 24 * 3600
    /** Open loans one lender may have at a time, so lending stays person to person. */
    const val MAX_OPEN = 20

    class Loan(val id: String, val book: String, val lender: String, val borrower: String, val dueAt: Long, val renewed: Boolean)

    private const val COLUMNS = "id, book_id, lender_id, borrower_id, due_at, renewed"
    private fun read(r: ResultSet) = Loan(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getLong(5), r.getInt(6) == 1)
    private fun list(db: Connection, where: String, vararg args: String): List<Loan> =
        db.prepareStatement("SELECT $COLUMNS FROM book_loan WHERE ended_at IS NULL $where ORDER BY due_at").use {
            args.forEachIndexed { i, a -> it.setString(i + 1, a) }
            it.executeQuery().use { r -> buildList { while (r.next()) add(read(r)) } }
        }

    /** Ends every open loan that is past due, telling both readers. */
    fun expire(db: Connection, now: Long) {
        val due = db.prepareStatement("SELECT $COLUMNS FROM book_loan WHERE ended_at IS NULL AND due_at<=?").use {
            it.setLong(1, now); it.executeQuery().use { r -> buildList { while (r.next()) add(read(r)) } }
        }
        due.forEach { end(db, it, "expired", now) }
    }

    /** [borrower]'s open loan of [book], if any. */
    fun open(db: Connection, borrower: String, book: String, now: Long): Loan? {
        expire(db, now)
        return list(db, "AND borrower_id=? AND book_id=?", borrower, book).firstOrNull()
    }

    fun byId(db: Connection, id: String, now: Long): Loan? {
        expire(db, now)
        return list(db, "AND id=?", id).firstOrNull()
    }

    /** Open loans [borrower] holds, soonest due first. */
    fun borrowed(db: Connection, borrower: String, now: Long): List<Loan> {
        expire(db, now)
        return list(db, "AND borrower_id=?", borrower)
    }

    /** Open loans of [book] made by [lender]. */
    fun lent(db: Connection, lender: String, book: String, now: Long): List<Loan> {
        expire(db, now)
        return list(db, "AND lender_id=? AND book_id=?", lender, book)
    }

    /** Lends [book] from [lender] to [borrower], who are both checked by the caller, and tells the borrower. */
    fun lend(db: Connection, book: String, lender: String, borrower: String, now: Long): Loan {
        if (lender == borrower) throw ReaderFailure("invalid_loan")
        if (open(db, borrower, book, now) != null) throw ReaderFailure("loan_exists")
        val count = db.prepareStatement("SELECT count(*) FROM book_loan WHERE lender_id=? AND ended_at IS NULL").use {
            it.setString(1, lender); it.executeQuery().use { r -> r.next(); r.getInt(1) }
        }
        if (count >= MAX_OPEN) throw ReaderFailure("loan_limit")
        val loan = Loan(UUID.randomUUID().toString(), book, lender, borrower, now + SECONDS, false)
        db.prepareStatement("INSERT INTO book_loan(id, book_id, lender_id, borrower_id, lent_at, due_at) VALUES(?,?,?,?,?,?)").use {
            it.setString(1, loan.id); it.setString(2, book); it.setString(3, lender); it.setString(4, borrower)
            it.setLong(5, now); it.setLong(6, loan.dueAt); it.executeUpdate()
        }
        val title = ReaderAccountStore.title(db, book)
        tell(db, borrower, loan, "${readerName(db, lender)} lent you $title",
            "It's yours to read until ${day(loan.dueAt)}. Your place, notes and highlights stay yours after you give it back.", now)
        return loan
    }

    /** One renewal: [DAYS] more days from when the loan was due. */
    fun renew(db: Connection, loan: Loan): Loan {
        if (loan.renewed) throw ReaderFailure("loan_renewed")
        val due = loan.dueAt + SECONDS
        db.prepareStatement("UPDATE book_loan SET due_at=?, renewed=1 WHERE id=? AND ended_at IS NULL AND renewed=0").use {
            it.setLong(1, due); it.setString(2, loan.id); if (it.executeUpdate() != 1) throw ReaderFailure("loan_not_found")
        }
        return Loan(loan.id, loan.book, loan.lender, loan.borrower, due, true)
    }

    /**
     * Ends [loan] for [reason], takes back the borrower's offline access to the book, and tells whoever didn't end it.
     * The borrower's own notes, place and reading stay.
     */
    fun end(db: Connection, loan: Loan, reason: String, now: Long) {
        val ended = db.prepareStatement("UPDATE book_loan SET ended_at=?, ended_reason=? WHERE id=? AND ended_at IS NULL").use {
            it.setLong(1, now); it.setString(2, reason); it.setString(3, loan.id); it.executeUpdate()
        }
        if (ended != 1) return
        OfflineCopies.revoke(db, loan.borrower, loan.book)
        val title = ReaderAccountStore.title(db, loan.book)
        val kept = "Your place, notes and highlights stay yours."
        when (reason) {
            "returned" -> tell(db, loan.lender, loan, "${readerName(db, loan.borrower)} gave back $title", "It's no longer lent to anyone.", now)
            "recalled" -> tell(db, loan.borrower, loan, "${readerName(db, loan.lender)} asked for $title back", kept, now)
            "expired" -> {
                tell(db, loan.borrower, loan, "Your loan of $title has ended", "It went back to ${readerName(db, loan.lender)}. $kept", now)
                tell(db, loan.lender, loan, "$title is back", "${readerName(db, loan.borrower)}'s loan ended.", now)
            }
            "lender_lost_access" -> tell(db, loan.borrower, loan, "Your loan of $title has ended",
                "${readerName(db, loan.lender)} can no longer open it. $kept", now)
            "lending_off" -> tell(db, loan.borrower, loan, "Your loan of $title has ended", "Your server's owner turned lending off. $kept", now)
        }
    }

    /** Ends every open loan, for when the owner turns lending off. */
    fun endAll(db: Connection, now: Long) {
        list(db, "").forEach { end(db, it, "lending_off", now) }
    }

    fun readerName(db: Connection, id: String): String =
        db.prepareStatement("SELECT name FROM library_reader WHERE id=?").use {
            it.setString(1, id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: "A reader"

    /** Active readers of the home library, other than [except], A to Z. */
    fun household(db: Connection, connection: String, except: Set<String>): List<LoanCandidate> =
        db.prepareStatement("SELECT id, name FROM library_reader WHERE connection_id=? AND active=1 ORDER BY name COLLATE NOCASE").use {
            it.setString(1, connection)
            it.executeQuery().use { r -> buildList { while (r.next()) if (r.getString(1) !in except) add(LoanCandidate(r.getString(1), r.getString(2))) } }
        }

    // Each note replaces the last one about the same loan, so a reader's Inbox holds one line per loan.
    private fun tell(db: Connection, reader: String, loan: Loan, title: String, body: String, now: Long) =
        ReaderAccountStore.postInbox(db, reader, "loan", title, body, "loan:${loan.id}", loan.book, null, now)

    private fun day(at: Long): String = DateTimeFormatter.ofPattern("MMMM d", Locale.US).format(Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault()))
}
