import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/lending.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'recording_keep.dart';

String _date(BuildContext context, int seconds) =>
    _day(MaterialLocalizations.of(context), seconds);

String _day(MaterialLocalizations dates, int seconds) =>
    dates.formatMediumDate(DateTime.fromMillisecondsSinceEpoch(seconds * 1000));

String loanLabel(BuildContext context, BookLoans? loans) {
  final w = context.words;
  return switch (loans) {
    BookLoans(:final borrowed?) => w.libraryMenuBorrowedFrom(borrowed.lender),
    BookLoans(:final lent) when lent.isNotEmpty => w.libraryMenuLentTo(
      lent.map((copy) => copy.borrower).join(', '),
    ),
    _ => w.libraryMenuLend,
  };
}

String borrowedUntil(BuildContext context, BorrowedCopy loan) => context.words
    .libraryBookBorrowedUntil(loan.lender, _date(context, loan.dueAt));

String? borrowedLine(BuildContext context, CatalogBook book) =>
    switch (book.loan) {
      final loan? => borrowedUntil(context, loan),
      null => null,
    };

String? loanStanding(BuildContext context, CatalogBook book) =>
    switch (book.loan) {
      final loan? => context.words.libraryBookLoanShort(
        loan.lender,
        MaterialLocalizations.of(context).formatShortMonthDay(
          DateTime.fromMillisecondsSinceEpoch(loan.dueAt * 1000),
        ),
      ),
      null => null,
    };

class LoanLine extends StatelessWidget {
  const LoanLine(this.loan, {super.key});
  final BorrowedCopy loan;
  @override
  Widget build(BuildContext context) => ListTile(
    leading: const WpGlyph(Icons.people_outline),
    title: Text(borrowedUntil(context, loan)),
  );
}

class LoanActions extends StatefulWidget {
  const LoanActions(this.session, this.book, {required this.open, super.key});
  final LibrarySession session;
  final CatalogBook book;
  final void Function(Lending lending, BookLoans loans) open;
  @override
  State<LoanActions> createState() => _LoanActions();
}

class _LoanActions extends State<LoanActions> {
  late final lending = Lending(widget.session.api, widget.book.id);
  late final Future<BookLoans> request = lending.load();

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: request,
    builder: (context, snapshot) {
      final loans = snapshot.data;
      final borrowed = loans?.borrowed ?? widget.book.loan;
      final look = displayOf(context).roomy ? KeepLook.row : KeepLook.phone;
      return Column(
        children: [
          if (loans != null &&
              (loans.borrowed != null ||
                  loans.enabled ||
                  loans.lent.isNotEmpty))
            ListTile(
              leading: const WpGlyph(Icons.people_outline),
              title: Text(loanLabel(context, loans)),
              onTap: () => widget.open(lending, loans),
            ),
          if (snapshot.connectionState == ConnectionState.done &&
              borrowed == null &&
              widget.session.downloads != null) ...[
            if (!widget.book.recorded)
              KeepBook(widget.session.downloads!, widget.book, look: look),
            if (widget.book.recording?.playable ?? false)
              KeepRecording(widget.session.downloads!, widget.book, look: look),
          ],
        ],
      );
    },
  );
}

class LoanPage extends StatefulWidget {
  const LoanPage(this.lending, this.initial, this.changed, {super.key});
  final Lending lending;
  final BookLoans initial;
  final VoidCallback changed;
  @override
  State<LoanPage> createState() => _LoanPageState();
}

class _LoanPageState extends State<LoanPage> {
  late BookLoans data = widget.initial;
  late BorrowedCopy? borrowed = data.borrowed;
  bool busy = false;
  String? message;

  Future<void> change(Future<String?> Function() write) async {
    if (busy) return;
    setState(() {
      busy = true;
      message = null;
    });
    try {
      message = await holdPage(context, write);
      if (message == null) {
        if (mounted) {
          leavePage(context, true);
        } else {
          widget.changed();
        }
      } else {
        widget.changed();
      }
    } on Object catch (e) {
      message = humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Widget row(IconData icon, String label, Future<String?> Function() write) =>
      ListTile(
        leading: WpGlyph(icon),
        title: Text(label),
        onTap: busy ? null : () => change(write),
      );

  @override
  Widget build(BuildContext context) {
    final words = context.words, dates = MaterialLocalizations.of(context);
    return Subpage.flowing(
      borrowed == null ? words.libraryMenuLend : words.libraryMenuBorrowed,
      (context) => Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 700),
          child: ListView(
            padding: flowInsets(
              context,
              EdgeInsets.all(onPhone(context, UiEdge.page, 22)),
            ),
            children: [
              if (borrowed case final loan?) ...[
                text(
                  words.libraryMenuBorrowedNote(
                    loan.lender,
                    _day(dates, loan.dueAt),
                  ),
                  17,
                  height: 1.5,
                ),
                gap(16),
                if (loan.canRenew)
                  row(Icons.update, words.libraryMenuRenew, () async {
                    final next = await widget.lending.renew(loan.id);
                    borrowed = next;
                    return words.libraryMenuRenewed(_day(dates, next.dueAt));
                  })
                else
                  text(
                    context.words.clientYouVeRenewedItOnceAlready,
                    15,
                    color: muted,
                  ),
                row(
                  Icons.undo,
                  words.libraryMenuGiveBack(loan.lender),
                  () async {
                    await widget.lending.end(loan.id);
                    return null;
                  },
                ),
              ] else ...[
                text(
                  data.enabled
                      ? context.words.clientLendItToSomeoneInYourHousehold
                      : context.words.clientYourServerSOwnerHasTurnedLending,
                  17,
                  height: 1.5,
                ),
                gap(16),
                for (final copy in data.lent)
                  row(
                    Icons.person_outline,
                    words.libraryMenuAskBack(
                      copy.borrower,
                      _day(dates, copy.dueAt),
                    ),
                    () async {
                      await widget.lending.end(copy.id);
                      data = await widget.lending.load();
                      return words.libraryMenuAskedBack(copy.borrower);
                    },
                  ),
                if (data.enabled)
                  for (final reader in data.candidates)
                    row(
                      Icons.people_outline,
                      words.libraryMenuLendTo(reader.name),
                      () async {
                        data = await widget.lending.lend(reader.id);
                        final copy = data.lent
                            .where((c) => c.borrower == reader.name)
                            .firstOrNull;
                        return copy == null
                            ? words.libraryMenuLentTo(reader.name)
                            : words.libraryMenuLentUntil(
                                reader.name,
                                _day(dates, copy.dueAt),
                              );
                      },
                    ),
                if (data.enabled &&
                    data.lent.isEmpty &&
                    data.candidates.isEmpty)
                  text(
                    context.words.clientThereSNoOneElseInYour,
                    15,
                    color: muted,
                  ),
              ],
              if (busy) const LinearProgressIndicator(),
              if (message != null)
                Semantics(liveRegion: true, child: Text(message!)),
            ],
          ),
        ),
      ),
    );
  }
}
