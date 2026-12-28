import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/lending.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/reader_sheet.dart';
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'download_controls.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'recording_keep.dart';
import 'settings/form_sheet.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';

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

Future<bool?> showLoans(
  BuildContext context,
  Lending lending,
  BookLoans loans,
  VoidCallback changed,
) async {
  ModalRoute<Object?>? sheet;
  final given = await showPhoneFormOf<bool>(
    context,
    Builder(
      builder: (context) {
        sheet = ModalRoute.of(context);
        return LoanSheet(lending, loans, changed);
      },
    ),
  );
  if (given != true) await sheet?.completed;
  return given;
}

class LoanSheet extends StatefulWidget {
  const LoanSheet(this.lending, this.initial, this.changed, {super.key});
  final Lending lending;
  final BookLoans initial;
  final VoidCallback changed;
  @override
  State<LoanSheet> createState() => _LoanSheet();
}

class _LoanSheet extends State<LoanSheet> {
  static const _indent = 58.0;

  late BookLoans data = widget.initial;
  late BorrowedCopy? borrowed = data.borrowed;
  bool busy = false;
  Retold? messageSaid;
  String? get message => messageSaid?.call(shownWords);

  Future<void> change(Future<Retold?> Function() write) async {
    if (busy) return;
    setState(() {
      busy = true;
      messageSaid = null;
    });
    try {
      messageSaid = await holdPage(context, write);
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
      messageSaid = (_) => humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Widget row(IconData icon, String label, Future<Retold?> Function() write) =>
      PhoneRow(
        label,
        leading: WpGlyph(icon, size: 24, color: Tones.of(context).ink),
        disclosure: false,
        onTap: busy ? null : () => change(write),
      );

  List<Widget> _borrowed(BorrowedCopy loan) {
    final words = context.words, dates = MaterialLocalizations.of(context);
    return [
      PhoneGroup(
        [
          if (loan.canRenew)
            row(Icons.update, words.libraryMenuRenew, () async {
              final next = await widget.lending.renew(loan.id);
              borrowed = next;
              return (ReaderStrings w) => w.libraryMenuRenewed(
                _day(MaterialLocalizations.of(context), next.dueAt),
              );
            }),
          row(Icons.undo, words.libraryMenuGiveBack(loan.lender), () async {
            await widget.lending.end(loan.id);
            return null;
          }),
        ],
        indent: _indent,
        footer: [
          if (!loan.canRenew) words.clientYouVeRenewedItOnceAlready,
          words.libraryMenuBorrowedNote(loan.lender, _day(dates, loan.dueAt)),
        ].join(' '),
      ),
    ];
  }

  List<Widget> _own() {
    final words = context.words, dates = MaterialLocalizations.of(context);
    final rows = [
      for (final copy in data.lent)
        row(
          Icons.person_outline,
          words.libraryMenuAskBack(copy.borrower, _day(dates, copy.dueAt)),
          () async {
            await widget.lending.end(copy.id);
            data = await widget.lending.load();
            return (ReaderStrings w) => w.libraryMenuAskedBack(copy.borrower);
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
              return (ReaderStrings w) => copy == null
                  ? w.libraryMenuLentTo(reader.name)
                  : w.libraryMenuLentUntil(
                      reader.name,
                      _day(MaterialLocalizations.of(context), copy.dueAt),
                    );
            },
          ),
    ];
    final note = data.enabled
        ? words.clientLendItToSomeoneInYourHousehold
        : words.clientYourServerSOwnerHasTurnedLending;
    return [
      if (rows.isNotEmpty)
        PhoneGroup(rows, indent: _indent, footer: note)
      else
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 20),
          child: text(
            data.enabled ? words.clientThereSNoOneElseInYour : note,
            PhoneType.row,
            height: 1.35,
          ),
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        gap(9),
        const SheetGrip(),
        SettingsHeading(
          borrowed == null ? words.libraryMenuLend : words.libraryMenuBorrowed,
          leading: circle(
            words.commonClose,
            Icons.close_rounded,
            () => Navigator.maybePop(context),
          ),
        ),
        Flexible(
          child: SingleChildScrollView(
            padding: const EdgeInsets.fromLTRB(16, 16, 16, 0),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (message case final said?)
                  Padding(
                    padding: const EdgeInsets.fromLTRB(12, 0, 12, 16),
                    child: Semantics(
                      liveRegion: true,
                      child: text(said, PhoneType.row, height: 1.35),
                    ),
                  ),
                ...switch (borrowed) {
                  final loan? => _borrowed(loan),
                  null => _own(),
                },
              ],
            ),
          ),
        ),
      ],
    );
  }
}
