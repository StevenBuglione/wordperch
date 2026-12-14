package wordperch.client

import io.ktor.client.request.get
import io.ktor.http.HttpMethod
import kotlinx.serialization.Serializable

/*
 * Lending a book to another reader in the household (#100). A loan lasts 21 days and renews once. The borrower reads
 * through the lender's access and never downloads the original; their notes and place stay their own.
 */

/** A loan as the borrower sees it; [dueAt] is in epoch seconds. */
@Serializable data class BorrowedLoan(val id: String, val lender: String, val dueAt: Long, val canRenew: Boolean)

/** A loan as the lender sees it: who has the book and until when. */
@Serializable data class LentLoan(val id: String, val borrower: String, val dueAt: Long)

/** A household reader a book may be lent to. */
@Serializable data class LoanCandidate(val id: String, val name: String)

/** Lending for one book: the reader's own loan of it, or the loans they made of it and whom else they could lend it to. */
@Serializable data class BookLoans(
    val enabled: Boolean,
    val borrowed: BorrowedLoan? = null,
    val lent: List<LentLoan> = emptyList(),
    val candidates: List<LoanCandidate> = emptyList(),
)

@Serializable private data class LendInput(val borrower: String)

suspend fun WordPerchClient.bookLoans(book: String): BookLoans = http.get("api/v2/books/$book/loans").expect()

suspend fun WordPerchClient.lend(book: String, borrower: String): BookLoans =
    change(HttpMethod.Post, "api/v2/books/$book/loans") { json(LendInput(borrower)) }.expect()

suspend fun WordPerchClient.renewLoan(loan: String): BorrowedLoan = change(HttpMethod.Post, "api/v2/loans/$loan/renew").expect()

suspend fun WordPerchClient.endLoan(loan: String) { change(HttpMethod.Delete, "api/v2/loans/$loan").expect<Unit>() }
