import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../kit.dart';
import '../../ui/text_ruler.dart';
import '../../ui/whole_words.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'cover_faces.dart';
import 'group_parts.dart';
import 'parts.dart';
import 'seated_cover.dart';

class OpenSeries extends StatelessWidget {
  const OpenSeries(
    this.session,
    this.series,
    this.open, {
    this.edge = UiEdge.page,
    super.key,
  });
  final LibrarySession session;
  final CollectionRef series;
  final VoidCallback open;
  final double edge;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final next = series.covers.firstOrNull;
    final room = pageRoom(context, giantText(context) ? 32 : 148);
    final line = switch (next) {
      final book? when book.named && book.status == 'reading' =>
        words.libraryReadingThis(book.title),
      final book? when book.named => words.libraryNextThis(book.title),
      _ => words.libraryFinishedOf(series.read, series.count ?? 0),
    };
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: edge),
      child: CoverTinted(
        session,
        next,
        (context, tint) => FrontPanel(
          '${series.name}, $line',
          open,
          fill: tint,
          padding: const EdgeInsets.all(16),
          child: BesideOrBelow(
            CoverPile(session, series.covers, 112, step: 10),
            gap: 16,
            alignment: CrossAxisAlignment.end,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  series.name,
                  PhoneText.lead.size,
                  room: room,
                  weight: FontWeight.w700,
                  tracking: -.5,
                  height: 1.15,
                  lines: 3,
                ),
                gap(4),
                WholeWords(
                  line,
                  PhoneText.second.size,
                  room: room,
                  color: quietOnTint(context),
                  tracking: -.2,
                  lines: 3,
                ),
                gap(14),
                OrderLine(volumesOf(series)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class SeriesRow extends StatelessWidget {
  const SeriesRow(
    this.session,
    this.series,
    this.open, {
    this.last = false,
    super.key,
  });
  final LibrarySession session;
  final CollectionRef series;
  final VoidCallback open;
  final bool last;

  static const _pile = 92.0;

  static int _nameLines(TextScaler scaler) => _byText(scaler, 2, 4, 6);
  static int _authorLines(TextScaler scaler) => _byText(scaler, 1, 2, 3);
  static int _byText(TextScaler scaler, int usual, int large, int giant) =>
      scaler.scale(17) > 36
      ? giant
      : scaler.scale(10) > 14
      ? large
      : usual;

  static bool begun(CollectionRef series) =>
      series.status == 'reading' || series.read > 0;

  static double extent(
    TextRuler ruler,
    CollectionRef series, {
    required double width,
    required String count,
  }) {
    final giant = ruler.scaler.scale(17) > 36;
    final room = width - UiEdge.page - 28 - (giant ? 0 : 92);
    final words =
        16.5 +
        ruler.height(
          series.name,
          PhoneText.body.size,
          room: room,
          weight: FontWeight.w600,
          tracking: -.35,
          height: 1.2,
          lines: _nameLines(ruler.scaler),
          whole: true,
        ) +
        (series.author == null
            ? 0
            : 2 +
                  ruler.height(
                    series.author!,
                    PhoneText.second.size,
                    room: room,
                    tracking: -.2,
                    lines: _authorLines(ruler.scaler),
                  )) +
        8 +
        (begun(series)
            ? 4
            : ruler.height(count, PhoneText.note.size, room: room));
    final tall = words < _pile ? _pile : words;
    return giant ? _pile + 12 + tall : tall;
  }

  @override
  Widget build(BuildContext context) {
    final giant = giantText(context);
    final scaler = MediaQuery.textScalerOf(context);
    final count = bookCount(context, series.count ?? 0);
    return Press(
      [
        series.name,
        ?series.author,
        if (begun(series))
          context.words.libraryFinishedOf(series.read, series.count ?? 0)
        else
          count,
      ].join(', '),
      open,
      Padding(
        padding: const EdgeInsetsDirectional.only(start: UiEdge.page, end: 28),
        child: BesideOrBelow(
          SizedBox(
            width: 80,
            height: _pile,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: CoverPile(session, series.covers, 72, step: 8),
            ),
          ),
          child: Container(
            constraints: const BoxConstraints(minHeight: _pile),
            padding: const EdgeInsets.symmetric(vertical: 8),
            decoration: BoxDecoration(
              border: last ? null : Border(bottom: hairline(context)),
            ),
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                WholeWords(
                  series.name,
                  PhoneText.body.size,
                  room: pageRoom(context, giant ? 8 : 100),
                  weight: FontWeight.w600,
                  tracking: -.35,
                  lines: _nameLines(scaler),
                ),
                if (series.author case final author?) ...[
                  gap(2),
                  text(
                    author,
                    PhoneText.second.size,
                    color: quiet(context),
                    tracking: -.2,
                    lines: _authorLines(scaler),
                  ),
                ],
                gap(8),
                if (begun(series))
                  OrderLine(volumesOf(series), height: 4)
                else
                  text(count, PhoneText.note.size, color: quiet(context)),
              ],
            ),
          ),
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}
