import 'api.dart';

typedef Recipient = ({String id, String name});
typedef LentCopy = ({String id, String borrower, int dueAt});

class BorrowedCopy {
  BorrowedCopy(Json value)
    : id = value['id'] as String,
      lender = value['lender'] as String,
      dueAt = value['dueAt'] as int,
      canRenew = value['canRenew'] == true;
  final String id, lender;
  final int dueAt;
  final bool canRenew;

  static BorrowedCopy? read(Object? value) =>
      value is Json ? BorrowedCopy(value) : null;
}

class BookLoans {
  BookLoans(Json data)
    : enabled = data['enabled'] == true,
      borrowed = BorrowedCopy.read(data['borrowed']),
      lent = [
        for (final entry in (data['lent'] as List? ?? []).cast<Json>())
          (
            id: entry['id'] as String,
            borrower: entry['borrower'] as String,
            dueAt: entry['dueAt'] as int,
          ),
      ],
      candidates = [
        for (final entry in (data['candidates'] as List? ?? []).cast<Json>())
          (id: entry['id'] as String, name: entry['name'] as String),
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
      BookLoans(await api.get(Operation.readerBookLoans, path: {'id': book}));
  Future<BookLoans> lend(String reader) async => BookLoans(
    await api.get(
      Operation.readerLendBook,
      path: {'id': book},
      body: {'borrower': reader},
    ),
  );
  Future<BorrowedCopy> renew(String loan) async => BorrowedCopy(
    await api.get(Operation.readerRenewLoan, path: {'loan': loan}),
  );
  Future<void> end(String loan) async {
    await api.call(Operation.readerEndLoan, path: {'loan': loan});
  }
}
