import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/helpers.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../device_style.dart';
import '../front/parts.dart';
import '../front/reading_length.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_time.dart';
import '../settings/pane.dart';
import '../settings/route.dart';
import '../wide/column.dart';
import '../wide/nested.dart';

CoverRef coverOf(HelperBook book) => CoverRef(
  id: book.id,
  title: book.title,
  author: book.author,
  percent: book.progressPercent ?? 0,
  drawn:
      book.coverState == HelperBookCoverState.none ||
      book.coverState == HelperBookCoverState.replaced,
);

String helperBookName(BuildContext context, HelperBook book) => [
  ?book.day,
  book.title,
  ?book.author,
  ?helperBookTime(context, book),
  if (book.progressPercent case final percent?)
    context.words.libraryPercentRead(percent),
].join(', ');

String? helperBookTime(BuildContext context, HelperBook book) => switch ((
  book.length,
  spellMinutes(
    context,
    StyleScope.pace(context).minutes(book.wordsLeft, book.minutesLeft),
  ),
)) {
  (final length?, _) => length,
  (_, final left?) => timeLeft(context.words, left),
  _ => null,
};

String helperProblem(BuildContext context, Object error) => switch (error) {
  ApiFailure(code: 'helpers_off') => context.words.helpersTurnedOff,
  ApiFailure(code: 'helpers_full') => context.words.helpersEnough,
  ApiFailure(code: 'helper_enough') => context.words.helpersRests,
  ApiFailure(code: 'helper_entry_changed') => context.words.helpersEntryChanged,
  _ => humanError(error),
};

Future<T?> pushHelper<T>(
  BuildContext context,
  Widget page, {
  bool instead = false,
  WidgetBuilder? bar,
}) {
  final sheet = staysInSettingsSheet(context);
  final shown = sheet || SettingsPane.of(context) != null
      ? page
      : CollectionDock.beside(context, page, bar: bar);
  final next = SettingsDetail<T>(
    builder: (_) => shown,
    sheet: sheet,
    reduced: MediaQuery.disableAnimationsOf(context),
  );
  final navigator = Navigator.of(context);
  return instead
      ? navigator.pushReplacement<T, Object?>(next)
      : navigator.push<T>(next);
}

Future<void> openHelperBook(
  BuildContext context,
  LibrarySession session,
  String id, {
  required bool read,
  required ValueChanged<CatalogBook> open,
}) async {
  try {
    final book = await session.catalog.book(id);
    if (!context.mounted) return;
    (read ? session.readBook ?? open : open)(book);
  } on Object catch (error) {
    if (context.mounted) toast(context, helperProblem(context, error));
  }
}

const helperColumn = 792.0;

bool _framed(BuildContext context) =>
    SettingsPane.of(context) == null && WideBody.of(context) != null;

class HelperRoom extends StatelessWidget {
  const HelperRoom(this.builder, {super.key});
  final Widget Function(BuildContext context, double side) builder;

  @override
  Widget build(BuildContext context) {
    if (!_framed(context)) return builder(context, 0);
    final around = MediaQuery.of(context);
    final side = math.max(
      0.0,
      WideColumn.side(context, most: helperColumn) - UiEdge.page,
    );
    return MediaQuery(
      data: around.copyWith(
        size: Size(around.size.width - 2 * side, around.size.height),
      ),
      child: Builder(builder: (context) => builder(context, side)),
    );
  }
}

class HelperTop extends StatelessWidget {
  const HelperTop(this.row, {super.key});
  final Widget row;

  static double? edge(BuildContext context) => _framed(context) ? null : 16;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(top: inSettingsSheet(context) ? 10 : 0),
    child: row,
  );
}

class HelperButton extends StatelessWidget {
  const HelperButton(
    this.name,
    this.run, {
    this.icon,
    this.main = true,
    this.busy = false,
    super.key,
  });
  final String name;
  final VoidCallback? run;
  final IconData? icon;
  final bool main, busy;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final ink = !main
        ? tone.ink
        : tone.isDark
        ? Colors.black
        : tone.canvas;
    final words = Container(
      constraints: const BoxConstraints(minHeight: 54),
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
      alignment: Alignment.center,
      child: busy
          ? SizedBox.square(
              dimension: 22,
              child: CircularProgressIndicator(strokeWidth: 2.4, color: ink),
            )
          : Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 9,
              children: [
                if (icon case final mark? when !largeText(context))
                  WpGlyph(mark, size: 21, color: ink),
                Flexible(
                  child: text(
                    name,
                    PhoneText.body.size,
                    weight: FontWeight.w600,
                    tracking: -.3,
                    color: ink,
                    align: TextAlign.center,
                  ),
                ),
              ],
            ),
    );
    final face = main
        ? DecoratedBox(
            decoration: BoxDecoration(
              color: tone.ink,
              borderRadius: BorderRadius.circular(UiCorner.floating),
            ),
            child: words,
          )
        : GlassSurface(radius: 27, child: words);
    final act = busy ? null : run;
    return act == null
        ? Semantics(
            button: true,
            enabled: false,
            label: name,
            excludeSemantics: true,
            child: busy ? face : Opacity(opacity: .4, child: face),
          )
        : Press(name, act, face, radius: 27, grow: false);
  }
}

class HelperButtons extends StatelessWidget {
  const HelperButtons(this.buttons, {super.key});
  final List<Widget> buttons;

  @override
  Widget build(BuildContext context) => largeText(context)
      ? Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: buttons,
        )
      : Row(
          spacing: 12,
          children: [for (final button in buttons) Expanded(child: button)],
        );
}

class HelperQuoteFace extends StatelessWidget {
  const HelperQuoteFace(this.words, this.book, {super.key});
  final String words;
  final HelperBook? book;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        context.words.quoted(words),
        words.length > 170 || giantText(context)
            ? PhoneText.lead.size
            : PhoneText.title.size,
        book: true,
        optical: true,
        tracking: -.45,
        height: 1.3,
      ),
      if (book case final book?) ...[
        gap(14),
        text(
          book.title,
          PhoneText.second.size,
          weight: FontWeight.w600,
          tracking: -.2,
        ),
        if (book.author case final author?)
          text(author, PhoneText.second.size, color: quietOnTint(context)),
      ],
    ],
  );
}

class HelperCovers extends StatelessWidget {
  const HelperCovers(
    this.session,
    this.books,
    this.open, {
    this.height = 118,
    this.named = false,
    this.keep,
    super.key,
  });
  final LibrarySession session;
  final List<HelperBook> books;
  final ValueChanged<HelperBook> open;
  final double height;
  final bool named;
  final Object? keep;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    key: keep == null ? null : PageStorageKey(('helper-covers', keep)),
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: Row(
      crossAxisAlignment: named
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.end,
      spacing: named ? 18 : 14,
      children: [
        for (final book in books)
          Press(
            helperBookName(context, book),
            () => open(book),
            named ? _named(context, book) : _cover(book),
            radius: UiCorner.small,
          ),
      ],
    ),
  );

  Widget _cover(HelperBook book) =>
      SeatedCover(session, coverOf(book), height, widest: height * .72);

  Widget _named(BuildContext context, HelperBook book) => SizedBox(
    width: height * (largeText(context) ? 1 : .72),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          height: height,
          child: Align(
            alignment: AlignmentDirectional.bottomStart,
            child: _cover(book),
          ),
        ),
        gap(11),
        if (book.progressPercent case final percent?) ...[
          PlaceLine(percent),
          gap(9),
        ],
        text(
          book.title,
          PhoneText.second.size,
          weight: FontWeight.w600,
          tracking: -.2,
          height: 1.2,
          lines: 2,
        ),
        if (helperBookTime(context, book) ?? book.author case final line?)
          text(line, PhoneText.note.size, color: quiet(context), lines: 2),
      ],
    ),
  );
}
