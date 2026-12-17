import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;

typedef Recipient = ({String id, String name});
typedef LentCopy = ({String id, String borrower, int dueAt});
typedef BorrowedCopy = wire.BorrowedLoan;

class BookLoans {
  BookLoans(wire.BookLoans data)
    : enabled = data.enabled,
      borrowed = data.borrowed,
      lent = [
        for (final entry in data.lent ?? const <wire.LentLoan>[])
          (id: entry.id, borrower: entry.borrower, dueAt: entry.dueAt),
      ],
      candidates = [
        for (final entry in data.candidates ?? const <wire.LoanCandidate>[])
          (id: entry.id, name: entry.name_),
      ];

  final bool enabled;
  final BorrowedCopy? borrowed;
  final List<LentCopy> lent;
  final List<Recipient> candidates;
}

/// The server alone decides who can lend, borrow and renew.
class Lending {
  const Lending(this.api, this.book);
  final Api api;
  final String book;

  Future<BookLoans> load() async =>
      BookLoans(await ApiCalls(api).readerBookLoans(id: book));
  Future<BookLoans> lend(String reader) async => BookLoans(
    await ApiCalls(api).readerLendBook(
      id: book,
      body: wire.LendInput(borrower: reader),
    ),
  );
  Future<BorrowedCopy> renew(String loan) =>
      ApiCalls(api).readerRenewLoan(loan: loan);
  Future<void> end(String loan) => ApiCalls(api).readerEndLoan(loan: loan);
}
