import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/cover_lift.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'components.dart';
import 'cover_press.dart';
import 'front/reading_length.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'shelves.dart' show BookAction;

class VolumeRow extends StatelessWidget {
  const VolumeRow(
    this.session,
    this.book,
    this.open,
    this.next, {
    required this.active,
    required this.linked,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final bool next, active, linked;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final portrait = d.mobile && !d.short;
    final cover = BookCover(
      session,
      book,
      portrait
          ? 74
          : d.couch
          ? 126
          : 94,
    );
    final number = book.volumeNumber;
    final label = [
      if (number != null)
        portrait
            ? context.words.libraryVolumeNumber(number)
            : context.words.readerVolumeShort(number),
      if (book.status == 'finished')
        context.words.libraryStatusFinished
      else if (book.status == 'reading')
        soFar(context, book)
      else if (next)
        context.words.libraryUpNext,
    ].join('  ·  ');
    return Padding(
      padding: EdgeInsets.symmetric(vertical: portrait ? 0 : 6),
      child: CoverPress(
        session,
        book,
        '${book.title} $label',
        () => open(book),
        Padding(
          padding: portrait
              ? const EdgeInsets.symmetric(vertical: 10)
              : const EdgeInsets.all(10),
          child: Row(
            children: [
              CoverLift(linked ? linkedJacket(context, cover) : cover),
              gap(portrait ? 16 : 18),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text(
                      book.title,
                      d.couch ? 27 : 19,
                      weight: portrait ? FontWeight.w500 : FontWeight.w600,
                      tracking: portrait ? -.45 : 0,
                      lines: 3,
                      phone: PhoneText.body,
                    ),
                    if (label.isNotEmpty) ...[
                      gap(5),
                      text(
                        label,
                        d.couch ? 22 : 16,
                        color: portrait
                            ? active
                                  ? GlassSurface.selection(context)
                                  : Tones.of(context).coverCaption
                            : next
                            ? gold
                            : muted,
                        phone: PhoneText.second,
                      ),
                    ],
                  ],
                ),
              ),
              WpGlyph(
                Icons.chevron_right,
                size: portrait ? 17 : 24,
                color: muted,
              ),
            ],
          ),
        ),
        radius: onPhone(context, UiCorner.card, 16),
      ),
    );
  }
}
